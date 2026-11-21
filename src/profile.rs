use chk::{
    Action, AvatarContent, AvatarIconStyle, AvatarInput, AvatarView, Bumper, Context, Control,
    Display, Flow, FormComplete, FormHost, Icons, Input, ListItem, Offset, Page, PageType,
    PageView, StackPage, Theme,
};
use chk::design_system::{FormEvent, Photo};
use chk::profiles::PublicProfile;
use prism::air::Instance;
use prism::drawable::Component;
use prism::events::{ChildEvent, DynEvent, Event, OnEvent, on_event};
use ptsd::layout::Stack;
use ptsd::navigation::{AppPage, NavigationEvent};
use uuid::Uuid;

use crate::gallery::Gallery;

#[derive(Clone, Debug, Component)]
pub struct ProfileEditor {
    layout: Stack,
    page: StackPage<PageView>,
    #[skip]
    id: Uuid,
}

impl ProfileEditor {
    pub fn new(ctx: &mut Context, theme: &Theme, profile: Instance<PublicProfile>) -> ProfileEditor {
        let id = Uuid::new_v4();
        let mut editing = PublicProfile::editing(profile);
        if let PageType::Edit {items, ..} = &mut editing {
            let avatar = items.iter_mut().find(|item| item.id == "avatar").unwrap();
            let Input::Avatar {action, ..} = &mut avatar.input else {unreachable!()};
            *action = Some(Action::deferred_flow(move |_: &mut Context, theme: &Theme| {
                ProfileEditor::choices(id, theme)
            }));
        }
        ProfileEditor {
            layout: Stack::default(), page: FormHost::build_edit(&editing, ctx, theme, true), id,
        }
    }

    fn choices(id: Uuid, theme: &Theme) -> Flow {
        let upload = Action::custom(move |ctx: &mut Context, theme: &Theme| {
            let page = Gallery::pick(move |ctx: &mut Context, photo: Photo| {
                let avatar = AvatarContent::image(photo.image());
                ctx.emit(NavigationEvent::reset_with_fn(move |ctx: &mut Context| {
                    ctx.emit(AvatarSelected(id, avatar.clone()));
                }));
            });
            // Replacing this picker page returns directly to the editor and preserves its draft.
            FormComplete::Next(page).run(ctx, theme);
        });
        let mut choices = vec![ListItem::avatar(
            AvatarContent::icon(Icons::Photos, AvatarIconStyle::Primary),
            "Choose a photo", "", None, Some(upload), false, None,
        )];
        for (name, asset) in [("Sunny", "artwork/profile-sunny"), ("Cheeky", "artwork/profile-cheeky")] {
            let avatar = AvatarContent::image(theme.image(asset).unwrap());
            let chosen = avatar.clone();
            let select = Action::custom(move |ctx: &mut Context, _: &Theme| {
                let chosen = chosen.clone();
                ctx.emit(NavigationEvent::reset_with_fn(move |ctx: &mut Context| {
                    ctx.emit(AvatarSelected(id, chosen.clone()));
                }));
            });
            choices.push(ListItem::avatar(avatar, name, "", None, Some(select), false, None));
        }
        Flow::new(vec![Page::Static(Box::new(PageType::display(
            "Profile photo", vec![Display::list(None, choices, None)],
            None, Bumper::None, Offset::Start,
        )))])
    }
}

impl AppPage for ProfileEditor {}

#[on_event]
impl OnEvent<AvatarSelected> for ProfileEditor {
    fn on(&mut self, ctx: &mut Context, event: AvatarSelected) -> Vec<Box<dyn DynEvent>> {
        if event.0 == self.id {
            let control = self.page.content_mut().find::<Control>().unwrap();
            let input = control.0.as_mut().as_any_mut().downcast_mut::<AvatarInput>().unwrap();
            let mut children = input.children_mut();
            children[0].downcast_mut::<AvatarView>().unwrap().set_content(event.1);
            ctx.emit(FormEvent::Refresh(self.page.content().id()));
        }
        vec![]
    }
}

#[derive(Clone, Debug)]
struct AvatarSelected(Uuid, AvatarContent);

impl Event for AvatarSelected {
    fn pass(&self, _: &mut Context, children: &mut [ChildEvent<'_, AvatarSelected>]) {
        for child in children {*child.event = Some(self.clone());}
    }
}
