use chk::{
    Action, Bumper, Context, Display, Flow, FormComplete, Icons, Invitations, Page, PageType,
    PageView, PhotoCaptured, Theme,
};
use chk::design_system::{MessageContent, PageCallbacks, Photo, Task, Video, VideoClip};
use ramp::prism;
use prism::air::{Id, Instance, Name};
use prism::drawable::{Area, Component, Drawable, Instruction, Layout, LayoutTree, Rect, Shape};
use prism::drawable::shape::Variant;
use prism::events::{on_change, OnChange};
use prism::hardware::Image;
use ptsd::interactions::Button;
use ptsd::layout::Offset;
use ptsd::navigation::NavigationEvent;
use ptsd::media::NewVideo;

use std::{collections::HashSet, sync::{Arc, Mutex, OnceLock}};

use crate::squares::{Invitation, Square, SquareAction};

type DecodedPhoto = Arc<OnceLock<Image>>;
type PhotoLoading = Option<(usize, Task<()>)>;

#[derive(Debug, Clone, Component)]
pub struct Gallery {
    layout: SquareGrid,
    tiles: Vec<Button>,
    #[skip]
    photos: Vec<(Photo, DecodedPhoto)>,
    #[skip]
    loading: Arc<Mutex<PhotoLoading>>,
}

impl Gallery {
    pub fn new(_ctx: &mut Context, theme: &Theme, photos: Vec<(Photo, Action)>) -> Gallery {
        let mut pending = Vec::with_capacity(photos.len());
        let tiles = photos.into_iter().map(|(photo, action)| {
            let image = Arc::new(OnceLock::new());
            pending.push((photo, image.clone()));
            let tile = PhotoTile {
                image, icon: theme.icon_view(Icons::Photos, 32.0),
                background: Shape::new(theme.colors().get(ptsd::Background::Secondary).into(),
                    Variant::Rectangle),
            };
            let theme = theme.clone();
            let mut callback = action.get();
            Button::new(
                tile, None::<PhotoTile>, None::<PhotoTile>, None::<PhotoTile>, None::<PhotoTile>,
                move |ctx: &mut Context| callback(ctx, &theme), false,
            )
        }).collect();
        let loading = Arc::new(Mutex::new(Gallery::decode(&pending, 0)));
        Gallery {layout: SquareGrid::default(), tiles, photos: pending, loading}
    }

    pub fn album_page(
        title: &str, items: Vec<Display>, photos: Vec<(Photo, Action)>,
        header: Option<(Icons, Action)>, bumper: Bumper,
    ) -> PageType {
        let mut page = PageType::display(title, items, header, bumper, Offset::Start);
        if let PageType::Content {lifecycle, ..} = &mut page {
            *lifecycle = Some(Box::new(move |
                _: &mut Context, theme: &Theme, _: Option<chk::NavFn>, _: usize,
            | -> PageCallbacks {
                let theme = theme.clone();
                let photos = photos.clone();
                (None, None, Some(Box::new(move |page: &mut PageView, ctx: &mut Context| {
                    page.content_mut().children_mut().push(Box::new(Gallery::new(ctx, &theme, photos)));
                })))
            }));
        }
        page
    }

    pub fn pick(on_capture: impl PhotoCaptured + 'static) -> Page {
        let on_capture = Box::new(on_capture) as Box<dyn PhotoCaptured>;
        let mut page = PageType::display(
            "Choose a photo", vec![Display::icon(Icons::Photos),
                Display::instructions("Choose a photo from your library.")],
            None, Bumper::None, Offset::Center,
        );
        if let PageType::Content {lifecycle, ..} = &mut page {
            *lifecycle = Some(Box::new(move |
                _: &mut Context, theme: &Theme, _: Option<chk::NavFn>, _: usize,
            | -> PageCallbacks {
                let theme = theme.clone();
                let on_capture = on_capture.clone();
                (None, None, Some(Box::new(move |page: &mut PageView, ctx: &mut Context| {
                    let mut picked = ctx.hardware.pick::<Image>();
                    page.spawn(async move {
                        let image = picked.next().await?;
                        Ok(Task::spawn(move || Photo::from_image(&image)).next().await.flatten())
                    }, move |ctx, page, result: prism::hardware::PickResult<Option<Photo>>| {
                        match result {
                            Ok(Some(photo)) => on_capture.clone().captured(ctx, photo),
                            Ok(None) => {
                                *page.content_mut().children_mut() = Display::instructions(
                                    "This photo could not be opened. Go back and choose another photo.",
                                ).build(ctx, &theme);
                            }
                            Err(prism::hardware::Cancelled) => ctx.emit(NavigationEvent::Pop),
                        }
                    });
                })))
            }));
        }
        Page::Static(Box::new(page))
    }

    pub fn comment_video(ctx: &mut Context, theme: &Theme, mut party: Instance<Square>, photo: Id, source: NewVideo) {
        let data = party.pending();
        if !data.members.contains(&ctx.air.me()) || !data.photos.iter().any(|item| item.id == photo) {
            FormComplete::Error("This photo is no longer available to comment on.".into()).run(ctx, theme);
            return;
        }
        let members = data.members.clone();
        let party_token = data.invite_token;
        drop(data);
        let video = source.share(ctx, &members);
        let clip = ctx.air.instances::<VideoClip>().list().into_values()
            .find(|clip| clip.pending().id == video.clip).unwrap();
        let token = Id::hash(&("HeySquare.CommentVideo.v1", party_token, video.clip));
        let publisher = ctx.air.me();
        let nonce = Id::random();
        FormComplete::pending(async move {
            Invitations::<Invitation>::publish(clip, publisher, token).await;
            match party.send(SquareAction::AddCommentContent {
                photo, nonce, body: MessageContent::Video(video),
            }).confirmed().await {
                Ok(()) => FormComplete::None,
                Err(error) => FormComplete::Error(error),
            }
        }).run(ctx, theme);
    }

    pub fn comment_video_action(party: Instance<Square>, author: Name, video: Video) -> Action {
        Action::custom(move |ctx: &mut Context, theme: &Theme| {
            let data = party.pending();
            if !data.members.contains(&ctx.air.me()) {
                FormComplete::Error("You are no longer in this party.".into()).run(ctx, theme);
                return;
            }
            if !data.photos.iter().flat_map(|photo| &photo.comments).any(|comment|
                comment.author == author
                    && matches!(&comment.body, MessageContent::Video(stored) if stored == &video)) {
                FormComplete::Error("This video comment is no longer available.".into()).run(ctx, theme);
                return;
            }
            let token = Id::hash(&("HeySquare.CommentVideo.v1", data.invite_token, video.clip));
            drop(data);
            if VideoClip::find(ctx, video.clip).is_none() {
                let air = ctx.air.clone();
                let expected = video.clip;
                let party = party.clone();
                FormComplete::pending(async move {
                    let client = Invitations::<Invitation>::connect().await;
                    let mailbox = Invitations::<Invitation>::mailbox(token);
                    loop {
                        if !party.pending().members.contains(&air.me()) {return FormComplete::None;}
                        let clips = air.instances::<VideoClip>().list();
                        if clips.values().any(|clip| clip.pending().id == expected) {
                            return FormComplete::None;
                        }
                        let known: HashSet<_> = clips.into_keys().collect();
                        let mut clip = Invitations::<Invitation>::receive_from::<VideoClip>(
                            air.clone(), client.clone(), author, mailbox.clone(),
                            move |location| !known.contains(&Id::hash(location)),
                        ).await;
                        while clip.confirmed().is_none() {clip.next().await;}
                        if clip.confirmed().unwrap().id == expected {return FormComplete::None;}
                    }
                }).run(ctx, theme);
            }
            (Flow::new(vec![Page::Static(Box::new(PageType::video(video.clone(), None)))])
                .build(ctx, theme))(ctx, theme);
        })
    }

    fn decode(photos: &[(Photo, DecodedPhoto)], index: usize) -> PhotoLoading {
        let (photo, image) = photos.get(index)?.clone();
        Some((index, Task::spawn(move || {image.set(photo.image()).unwrap();})))
    }
}

#[on_change(async {
    let loading = self.loading.lock().unwrap().clone();
    let Some((index, mut task)) = loading else {return std::future::pending::<usize>().await;};
    task.next().await;
    index
})]
impl OnChange<usize> for Gallery {
    fn on_change(&mut self, _ctx: &mut Context, index: usize) {
        let mut loading = self.loading.lock().unwrap();
        if loading.as_ref().map(|(current, _)| *current) != Some(index) {return;}
        self.photos[index].1.get().unwrap();
        *loading = Gallery::decode(&self.photos, index + 1);
    }
}

#[derive(Debug, Clone, Default)]
struct SquareGrid {
    count: usize,
}

impl SquareGrid {
    fn side(width: f32) -> f32 {((width - 24.0) / 4.0).max(0.0)}
}

impl Layout for SquareGrid {
    fn request_width(&mut self, children: Vec<(f32, f32)>) -> (f32, f32) {
        self.count = children.len();
        (0.0, f32::MAX)
    }

    fn assign_width(&mut self, width: f32) -> Vec<f32> {
        vec![SquareGrid::side(width); self.count]
    }

    fn request_height(&mut self, width: f32, _children: Vec<(f32, f32)>) -> (f32, f32) {
        let rows = self.count.div_ceil(4);
        let height = rows as f32 * SquareGrid::side(width) + rows.saturating_sub(1) as f32 * 8.0;
        (height, height)
    }

    fn layout(&mut self, size: (f32, f32)) -> Vec<Area> {
        let side = SquareGrid::side(size.0);
        (0..self.count).map(|index| Area {
            offset: ((index % 4) as f32 * (side + 8.0),
                (index / 4) as f32 * (side + 8.0)),
            size: (side, side),
        }).collect()
    }
}

#[derive(Debug, Clone)]
struct PhotoTile {
    image: DecodedPhoto,
    icon: Box<dyn Drawable>,
    background: Shape,
}

impl Drawable for PhotoTile {
    fn request_width(&mut self) -> (f32, f32) {(0.0, f32::MAX)}
    fn request_height(&mut self, width: f32) -> (f32, f32) {(width, width)}

    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {
        self.icon.request_width();
        self.icon.request_height(32.0);
        LayoutTree(size, vec![((0.0, 0.0), self.icon.layout((32.0, 32.0)))])
    }

    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        let left = bound.0.max(offset.0);
        let top = bound.1.max(offset.1);
        let bound = (left, top,
            (bound.0 + bound.2).min(offset.0 + layout.0.0) - left,
            (bound.1 + bound.3).min(offset.1 + layout.0.1) - top);
        if bound.2 <= 0.0 || bound.3 <= 0.0 {return vec![];}
        let Some(image) = self.image.get() else {
            let mut instructions = self.background.draw(layout, offset, bound);
            let position = (offset.0 + (layout.0.0 - 32.0) / 2.0,
                offset.1 + (layout.0.1 - 32.0) / 2.0);
            instructions.extend(self.icon.draw(&layout.1[0].1, position, bound));
            return instructions;
        };
        let intrinsic = (image.dimensions.0 as f32, image.dimensions.1 as f32);
        let scale = (layout.0.0 / intrinsic.0).max(layout.0.1 / intrinsic.1);
        let size = (intrinsic.0 * scale, intrinsic.1 * scale);
        let position = (offset.0 + (layout.0.0 - size.0) / 2.0,
            offset.1 + (layout.0.1 - size.1) / 2.0);
        image.draw(&LayoutTree(size, vec![]), position, bound)
    }
}
