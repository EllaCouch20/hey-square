use chk::{App, Assets, ChkTheme, Color, Context, Icons, Invitations, RootInfo, Theme};
use pelican_ui::components::AspectRatioImage;
use pelican_ui::interface::general::Interface;
use pelican_ui::interface::navigation::Navigator;
use prism::drawable::{Component, Drawable, Instruction, Item, LayoutTree, Rect, Svg};
use prism::events::{DynEvent, ListenCallback, ListenFuture};
use prism::hardware::Image;
use ptsd::layout::{Column, Offset, Padding, Size};

mod squares;
use squares::{Invitation, Square};
mod gallery;
mod profile;
mod ui;
use ui::HeySquare;

ramp::run!(chk::Application<HeySquare>);

impl App for HeySquare {
    type DesignSystem = chk::PelicanUi;
    type Invitation = Invitation;

    fn name() -> String {"Hey, Square!".into()}

    fn new(ctx: &mut Context) -> HeySquare {
        chk::profiles::PublicProfile::me(ctx);
        Square::start(&ctx.air);
        HeySquare
    }

    fn roots(&self, ctx: &mut Context, theme: &Theme, _: Option<&Invitations<Invitation>>) -> Vec<RootInfo> {
        HeySquare::navigation(ctx, theme)
    }

    fn theme(&self) -> ChkTheme {ChkTheme::Dark(Color::from_hex("#FC2664", 255))}

    fn assets(&self) -> Assets {
        Assets::new(vec![include_dir::include_dir!("$CARGO_MANIFEST_DIR/resources")])
    }

    fn invitations(&self, _: &mut Context) -> Option<Invitations<Invitation>> {
        Some(Invitations::new(
            |invitation: Invitation| invitation.url(), Invitation::parse,
            |_, invitation| HeySquare::open_invitation(invitation),
        ))
    }

    fn build(self, ctx: &mut Context) -> Box<dyn Drawable> {
        let theme = self.theme().build::<chk::PelicanUi>(self.assets());
        if let Some(key) = option_env!("GIPHY_API_KEY").filter(|key| !key.trim().is_empty()) {
            theme.configure_gifs(key);
        }
        let invitations = self.invitations(ctx).unwrap();
        invitations.attach(ctx);
        let roots = self.roots(ctx, &theme, Some(&invitations));
        let mut interface = theme.interface(ctx, roots, None);
        let image = theme.image("brand/wordmark").unwrap();
        let (width, height) = image.dimensions;
        // Reserve the PNG's aspect ratio in Pelican's SVG-only navigation slot.
        let source = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\"/>"
        );
        let wordmark = Svg::read(source.as_bytes()).unwrap();
        let native = interface.downcast_mut::<Interface>().unwrap();
        let mut children = native.children_mut();
        let navigation = children[0].downcast_mut::<ptsd::interfaces::Interface>().unwrap();
        if let ptsd::interfaces::Interface::Desktop {navigator: Some(navigator), ..} = navigation {
            let navigator = navigator.inner().as_mut().as_any_mut()
                .downcast_mut::<Navigator>().unwrap();
            let Navigator::Desktop {layout, brandmark, ..} = navigator else {unreachable!()};
            *brandmark = AspectRatioImage::svg(wordmark.clone(), 180.0);
            let width = Size::custom(|widths| (widths[0].0.max(widths[1].0), 232.0));
            *layout = Column::new(
                32.0, Offset::Center, width, Padding(0.0, 32.0, 0.0, 32.0), None,
            );
        }
        let interface = chk::FormHost::new(interface, theme.clone());
        let interface = chk::InvitationLinks::new(interface, theme.clone(), invitations);
        Box::new(BrandArtwork::new(Box::new(interface), &theme, wordmark))
    }
}

#[derive(Debug, Clone)]
struct BrandArtwork {
    inner: Box<dyn Drawable>,
    images: Vec<(Svg, Image)>,
    icons: Vec<(Svg, Svg)>,
}

impl BrandArtwork {
    fn new(inner: Box<dyn Drawable>, theme: &Theme, wordmark: Svg) -> BrandArtwork {
        let brand = theme.downcast_ref::<chk::PelicanUi>().unwrap().native_theme().brand();
        BrandArtwork {inner, images: vec![
            (wordmark, theme.image("brand/wordmark").unwrap()),
            (brand.app_icon.clone(), theme.image("brand/app_icon").unwrap()),
        ], icons: BrandArtwork::icons(theme)}
    }

    fn icons(theme: &Theme) -> Vec<(Svg, Svg)> {
        let native = theme.downcast_ref::<chk::PelicanUi>().unwrap().native_theme();
        [
            (Icons::Group, concat!(
                "<path d='M3.6 20.4 7.4 10.2q.3-.8.9-.2l6.2 6q.7.7-.2 1L4.4 21.1",
                "q-1.2.5-.8-.7ZM5.8 15l3.7 3.7M11.7 10.9q4.7-1.4 4.1-5.8",
                "M10 7.4l.2-3.1m6 9.4 4.6.7'/>",
                "<path d='m18.1 3.2 2.5.6-.5 2.5-2.5-.6.5-2.5Z'/>",
            )),
            (Icons::Profile, concat!(
                "<path d='m5.3 4.2 12-1q2.4-.2 2.6 2.3l.9 12q.2 2.3-2.3 2.5l-12 1",
                "q-2.4.2-2.6-2.3L3 6.7q-.2-2.3 2.3-2.5Z'/>",
                "<path d='m8.1 9.2.1.4m7-.9.1.4M8.3 14q3.8 4 7.4-.7'/>",
            )),
            (Icons::Messages, concat!(
                "<path d='m5 4 13-.7q2.5-.1 2.6 2.4l.4 9.1q.1 2.4-2.3 2.6l-7.8.5",
                "-5.3 3 .3-3.3Q3 17.4 2.9 15L2.5 6.6Q2.4 4.2 5 4Z'/>",
                "<path d='m7 9 10-.5M7.2 13l6.6-.4'/>",
            )),
            (Icons::Info, concat!(
                "<path d='m5.5 3.8 12.1.8q2.4.1 2.2 2.5l-.6 11q-.1 2.4-2.6 2.2l-11-.5",
                "q-2.3-.1-2.2-2.6L3.1 6q.1-2.4 2.4-2.2Z'/>",
                "<path d='m11.7 7.6.1.2m-1 4 1.7-.1-.5 4.4m-1.7.2 3.3-.2'/>",
            )),
            (Icons::Camera, concat!(
                "<path d='m4.4 7.3 3.4-.2 1.4-3 6-.3 1.6 2.8 2.8-.1q2-.1 2.1 2l.3 9",
                "q.1 2.1-2 2.2l-15 .6q-2 .1-2.1-2L2.4 9.5q-.1-2.1 2-2.2Z'/>",
                "<path d='M15.8 12.9q.2 3.9-3.6 4.1-3.7.1-3.9-3.6-.2-3.8 3.6-4 3.7-.2 3.9 3.5Z'/>",
            )),
            (Icons::Photos, concat!(
                "<path d='m7.7 3.6 11 .6q2 .1 1.9 2.2l-.6 11.2q-.1 2-2.2 1.9L6.7 19",
                "q-2.1-.1-1.9-2.2l.6-11.2q.1-2.1 2.3-2ZM2.5 8l-.6 12.3 12.8.8'/>",
                "<path d='m6 15 4-4.6 3.5 4 2.3-2.3 3.8 4.2'/><circle cx='15.5' cy='8.3' r='1.2'/>",
            )),
            (Icons::Send, concat!(
                "<path d='m3.2 9.2 17-6q1-.4.7.7l-5.1 17q-.3.9-.9.1L11 13 3.2 10q-.9-.4 0-.8Z",
                "M11 13l6-6'/>",
            )),
            (Icons::Copy, concat!(
                "<path d='m8.2 3.1 10.2.5q2 .1 1.9 2l-.5 10.2q-.1 2-2.1 1.9l-10.1-.5",
                "q-2-.1-1.9-2.1l.5-10q.1-2.1 2-2ZM3.1 7.2l-.5 12q-.1 1.7 1.6 1.8l10.7.5'/>",
            )),
            (Icons::Edit, concat!(
                "<path d='m4.1 15.3 11.8-12q1.2-1.2 2.4 0l2.3 2.3q1.2 1.2-.1 2.4L8.8 19.8",
                "l-6 .9 1.3-5.4ZM13.8 5.5l4.7 4.6M4.1 15.3l4.7 4.5'/>",
            )),
            (Icons::Leave, concat!(
                "<path d='M12 4.2 5.6 3.5q-2-.2-2.1 1.9L3 18.4q-.1 2.1 2 2l6.5-.4",
                "M8.5 12l12.4-.5m-4.4-4.1 4.4 4.1-4 4.6'/>",
            )),
            (Icons::Left, "<path d='m15.4 4.5-7.8 7.2 7 7.8'/>"),
            (Icons::Forward, "<path d='m8.6 4.5 7.8 7.2-7 7.8'/>"),
            (Icons::Close, "<path d='m5.4 5 13.2 14M18.2 5.3 5 18.5'/>"),
            (Icons::Add, "<path d='m12.6 3.7-1.1 16.6M3.8 11.3l16.4 1.1'/>"),
            (Icons::Check, "<path d='m4 12.6 5.2 5.5 10.9-12'/>"),
            (Icons::Delete, concat!(
                "<path d='m3.5 7 17-1M9 6.4l.4-3.2 5.4-.2.7 3M5.7 7l1.1 12",
                "q.2 2 2.1 1.9l7-.4q2-.1 2.1-2.1l.5-11.8M10 10.6l.4 6.4m3.8-6.6-.1 6.4'/>",
            )),
            (Icons::Emoji, concat!(
                "<path d='m5.7 3.7 12 .7q2.4.1 2.2 2.5l-.7 11q-.1 2.4-2.6 2.2l-11-.6",
                "q-2.4-.1-2.2-2.5L3.3 6q.1-2.5 2.4-2.3Z'/>",
                "<path d='m8.3 8.5.1.3m7 .2.1.3M7.5 13.2q4 5.1 8.3.5'/>",
            )),
            (Icons::Sticker, concat!(
                "<path d='m5.4 3.9 12.4-.7q2.3-.1 2.4 2.2l.5 8.7-6.8 6.6-8.3.2",
                "q-2.3.1-2.4-2.2L2.8 6.3q-.1-2.3 2.6-2.4Z",
                "M13.9 20.7l-.1-4.4q-.1-2 2-2.1l4.9-.1M7.5 8.5l.1.2m5-.4.1.2'/>",
            )),
            (Icons::Gif, concat!(
                "<path d='m4 4.7 15-.8q2-.1 2.1 2l.5 12q.1 2-2 2.1l-15 .7q-2 .1-2.1-2",
                "L2 6.8q-.1-2 2-2.1Z'/><path stroke-width='1.5' d='M8.7 9.1H6v6h3v-3H7.5",
                "m4.5-3v6m3-6v6m0-6h3m-3 3h2.5'/>",
            )),
            (Icons::QrCode, concat!(
                "<path d='m3 3 6 .3-.3 6-6-.3.3-6Zm12.1.3 5.8-.3.3 6-5.8.3-.3-6Z",
                "M3.1 15.1l6-.3.3 6-6 .3-.3-6Zm11.8-.6 3 .2-.1 3.2 3 .1.1 3m-6.7-3.3-.2 3.1'/>",
            )),
            (Icons::Capture, concat!(
                "<path d='M12 2.4c5.6.2 9.6 4.2 9.4 9.8-.2 5.7-4.3 9.6-10 9.3",
                "-5.5-.2-9.3-4.2-9-9.9.2-5.5 4.2-9.5 9.6-9.2Z'/>",
                "<path fill='white' stroke='none' d='M12 6.4c3.4.1 5.7 2.5 5.5 5.8",
                "-.1 3.3-2.5 5.6-5.8 5.4-3.2-.1-5.5-2.5-5.3-5.8.1-3.2 2.4-5.5 5.6-5.4Z'/>",
            )),
            (Icons::Paste, concat!(
                "<path d='m8 5-3.2.1q-2 .1-1.9 2.1l.6 12q.1 2 2.1 1.9l12-.6",
                "q2-.1 1.9-2.1l-.6-12q-.1-2-2.1-1.9L14 4.6m-6-2 6-.3.2 5-6 .3-.2-5Z",
                "m0 9.5 7-.4M8.2 16l5-.3'/>",
            )),
            (Icons::DownArrow, "<path d='m4.5 9 7.2 7.1L19.5 9'/>"),
            (Icons::Search, concat!(
                "<path d='M17.1 10.2q.3 7-6.7 7.3-6.8.3-7.2-6.6-.3-7 6.5-7.3",
                "7.1-.3 7.4 6.6Zm-1.8 6 5.3 5'/>",
            )),
            (Icons::Play, "<path d='m7 3.9 13 7.4q1.1.7 0 1.5L7.8 20q-1 .6-1.1-.6L6 4.6q0-1.3 1-.7Z'/>"),
            (Icons::Block, concat!(
                "<path d='M12 2.8c5.6.2 9.4 4.1 9.1 9.5-.2 5.5-4.3 9.2-9.7 8.9",
                "-5.4-.2-9.1-4.2-8.8-9.6.3-5.3 4.1-9 9.4-8.8ZM5.5 5.7 18.4 18'/>",
            )),
            (Icons::Warning, concat!(
                "<path d='M10.6 3.8q1.3-2.1 2.5.1l8.3 15q1 1.8-1.2 1.8L3.7 20",
                "q-2.1-.1-1-1.9l7.9-14.3ZM12 8.2l-.2 5.2m.1 3.5.1.2'/>",
            )),
            (Icons::Error, concat!(
                "<path d='m5.5 3.8 12.1.8q2.4.1 2.2 2.5l-.6 11q-.1 2.4-2.6 2.2l-11-.5",
                "q-2.3-.1-2.2-2.6L3.1 6q.1-2.4 2.4-2.2ZM12 7.7l-.3 5.7m-.1 3.3.1.2'/>",
            )),
        ].into_iter().map(|(icon, body)| {
            let source = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='-2 -2 28 28'>\
                <g fill='none' stroke='white' stroke-width='1.9' stroke-linecap='round' \
                stroke-linejoin='round'>{body}</g></svg>"
            );
            (native.icons().get(icon), Svg::read(source.as_bytes()).unwrap())
        }).collect()
    }
}

impl Drawable for BrandArtwork {
    fn request_width(&mut self) -> (f32, f32) {self.inner.request_width()}
    fn request_height(&mut self, width: f32) -> (f32, f32) {self.inner.request_height(width)}
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {self.inner.layout(size)}

    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        let mut instructions = self.inner.draw(layout, offset, bound);
        for instruction in &mut instructions {
            let Item::Svg(shape, svg, tint) = &instruction.item else {continue;};
            if let Some((_, icon)) = self.icons.iter().find(|(source, _)| source == svg) {
                instruction.item = Item::Svg(*shape, icon.clone(), *tint);
                continue;
            }
            let Some((_, image)) = self.images.iter().find(|(source, _)| source == svg) else {continue;};
            // Pelican's brand slots accept SVGs; keep their layout and render the original PNGs.
            let scale = (shape.width / image.dimensions.0 as f32)
                .min(shape.height / image.dimensions.1 as f32);
            let width = image.dimensions.0 as f32 * scale;
            let height = image.dimensions.1 as f32 * scale;
            instruction.offset.0 += (shape.width - width) / 2.0;
            instruction.offset.1 += (shape.height - height) / 2.0;
            let mut shape = *shape;
            shape.width = width;
            shape.height = height;
            instruction.item = Item::Image(shape, image.clone(), None);
        }
        instructions
    }

    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        self.inner.event(ctx, layout, event);
    }

    fn changed(&mut self) -> ListenFuture<'_> {
        Box::pin(async move {
            let callback = self.inner.as_mut().changed().await;
            Box::new(move |target: &mut dyn std::any::Any, ctx: &mut Context| {
                let target = target.downcast_mut::<BrandArtwork>().unwrap();
                callback(target.inner.as_mut().as_any_mut(), ctx);
            }) as ListenCallback
        })
    }
}
