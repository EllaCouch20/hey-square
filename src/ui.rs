use chk::{
    Action, ActionItem, AvatarContent, AvatarIconStyle, AvatarPurpose, Bumper, Context,
    ContractWatch, Display, Flow,
    Form, FormAction, FormComplete, FormItem, FormValidState, FormValues, Icons, ListItem,
    ListWatch, Offset, Page, PageType, Root, RootIcon, RootInfo, Theme, ValueItem,
};
use chk::design_system::{
    AttachmentEvent, AvatarValue, Footer, MessageBarEvent, MessageContent, MessageView,
    PageCallbacks, PageView, Photo, ProfileView, SendEvent, Timestamp,
};
use chk::profiles::PublicProfile;
use ptsd::navigation::NavigationEvent;
use ramp::prism::air::{Id, Instance, Name};
use ramp::prism::events::DynEvent;
use ramp::prism::hardware::Data;
use uuid::Uuid;

use crate::gallery::Gallery;
use crate::profile::ProfileEditor;
use crate::squares::{Invitation, JoinRequest, JoinStatus, Square, SquareAction};

pub struct HeySquare;

impl HeySquare {
    pub fn navigation(ctx: &mut Context, theme: &Theme) -> Vec<RootInfo> {
        let profile = PublicProfile::me(ctx);
        let avatar = AvatarValue::watch(profile.clone(), async |profile| {profile.next().await;},
            |profile| profile.pending().avatar.clone());
        vec![
            RootInfo::icon(ctx, theme, Icons::Group, "Parties", Root::custom(HeySquare::home())),
            RootInfo::icon(ctx, theme, Icons::Profile, "Squares", Root::custom(HeySquare::squares())),
            RootInfo {icon: RootIcon::Avatar(avatar), label: "Profile".into(),
                page: Box::new(ProfileEditor::new(ctx, theme, profile))},
        ]
    }

    pub fn home() -> Page {
        Page::watching((ListWatch::<Square>::default(), ListWatch::<JoinRequest>::default()),
            |ctx: &mut Context, theme: &Theme, (mut parties, requests): (Vec<Instance<Square>>, Vec<Instance<JoinRequest>>)| {
                let me = ctx.air.me();
                let received: Vec<_> = parties.iter().map(|party| party.id()).collect();
                parties.retain(|party| party.pending().members.contains(&me));
                parties.sort_by_key(|party| std::cmp::Reverse(party.pending().created_at));
                let mut rows: Vec<_> = parties.iter().map(|party| {
                    let data = party.pending();
                    let cover = data.photo.clone().unwrap_or_else(||
                        AvatarContent::image(theme.image("artwork/party-placeholder").unwrap()));
                    let subtitle = format!("{} {}", data.photos.len(),
                        if data.photos.len() == 1 {"photo"} else {"photos"});
                    ListItem::avatar(cover, &data.title, &subtitle, None,
                        Some(Action::flow(Flow::new(vec![HeySquare::album(party.clone())]))), false, None)
                }).collect();
                rows.extend(requests.into_iter().filter(|request| {
                    let request = request.pending();
                    request.applicant == me && request.inviter != request.applicant
                        && !parties.iter().any(|party| party.id() == request.square)
                        && (request.status != JoinStatus::Joined || !received.contains(&request.square))
                }).map(|request| {
                    let status = match request.pending().status {
                        JoinStatus::Pending => "Joining your Party…",
                        JoinStatus::Joined => "Downloading your Party",
                        JoinStatus::Invalid => "Ask for a new invite",
                        JoinStatus::Ready => "Invite ready",
                    };
                    ListItem::plain("Party invitation", status, None,
                        Some(Action::flow(Flow::new(vec![HeySquare::joining(request)]))), false, None)
                }));
                PageType::root("Parties", vec![], vec![Display::list(None, rows,
                    Some("You are not part of any parties.\nGet started by joining or creating one."))], None,
                    Some(("Join".into(), HeySquare::join_action())),
                    Some(("Create".into(), HeySquare::create_action())))
            })
    }

    pub fn squares() -> Page {
        Page::watching((ListWatch::<Square>::default(), ListWatch::<PublicProfile>::default()),
            |ctx: &mut Context, _: &Theme, (parties, _): (Vec<Instance<Square>>, _)| {
                let me = ctx.air.me();
                let mut members = Vec::new();
                for party in parties {
                    let party = party.pending();
                    if party.members.contains(&me) {
                        members.extend(party.members.iter().copied().filter(|name| *name != me));
                    }
                }
                members.sort();
                members.dedup();
                let mut profiles = members.into_iter().map(|name| {
                    PublicProfile::from_name(ctx, name)
                        .map(|profile| profile.pending().to_view())
                        .unwrap_or_else(|| ProfileView {
                            name, username: "Loading…".into(), pfp: AvatarContent::default(),
                        })
                }).collect::<Vec<_>>();
                profiles.sort_by_cached_key(|profile| (profile.username.to_lowercase(), profile.name));
                let rows = profiles.into_iter().map(|profile| {
                    ListItem::avatar(profile.pfp, &profile.username, "", None,
                        Some(Action::flow(Flow::new(vec![HeySquare::uploader_profile(profile.name)]))),
                        false, None)
                }).collect();
                PageType::root("Squares", vec![], vec![Display::list(None, rows,
                    Some("People you share parties with appear here."))], None, None, None)
            })
    }

    pub fn create_action() -> Action {
        Action::deferred_flow(|ctx: &mut Context, _: &Theme| {
            let party = Square::create(&ctx.air);
            Flow::new(vec![HeySquare::album(party)])
        })
    }

    pub fn join_action() -> Action {
        Action::deferred_flow(|_: &mut Context, _: &Theme| {
            let input = FormItem::text("link", Uuid::new_v4(), "Join a Party", "Paste a join link",
                Some(vec![FormAction::Paste, FormAction::scan_qr_code("Scan a Party's QR code.")]),
                |_: &mut Context, value: String| {
                    if value.trim().is_empty() {return FormValidState::Invalid;}
                    match Invitation::parse(&value) {
                        Some(_) => FormValidState::Valid,
                        None => FormValidState::InvalidWithData("Use a Hey, Square! Party invitation.".into()),
                    }
                });
            Flow::from_form(Form::flow(vec![input], None, None,
                Box::new(|ctx: &mut Context, values: &FormValues| {
                    match Invitation::parse(values.text("link").unwrap_or_default()) {
                        Some(invitation) => FormComplete::Next(HeySquare::join(ctx, invitation)),
                        None => FormComplete::Error("This is not a Hey, Square! invitation.".into()),
                    }
                })))
        })
    }

    pub fn open_invitation(invitation: Invitation) -> Action {
        Action::deferred_flow(move |ctx: &mut Context, _: &Theme|
            Flow::new(vec![HeySquare::join(ctx, invitation)]))
    }

    pub fn join(ctx: &mut Context, invitation: Invitation) -> Page {
        if let Some(party) = ctx.air.instances::<Square>().list().get(&invitation.square)
            && party.pending().members.contains(&ctx.air.me()) {
            return HeySquare::album(party.clone());
        }
        HeySquare::joining(invitation.join(&ctx.air))
    }

    pub fn joining(request: Instance<JoinRequest>) -> Page {
        Page::watching((ContractWatch::new(request), ListWatch::<Square>::default()),
            |ctx: &mut Context, _: &Theme, (request, parties): (Instance<JoinRequest>, Vec<Instance<Square>>)| {
                let request = request.pending();
                if let Some(party) = parties.into_iter().find(|party| party.id() == request.square
                    && party.pending().members.contains(&ctx.air.me())) {
                    return HeySquare::album_page(ctx, party);
                }
                let message = match request.status {
                    JoinStatus::Pending => "Joining your Party…\nYou can return to Parties while it loads.",
                    JoinStatus::Joined => "Your Party is downloading. It will appear here when ready.",
                    JoinStatus::Invalid => "This invitation is no longer available. Ask for a new join link.",
                    JoinStatus::Ready => "Your invitation is ready to share.",
                };
                PageType::display("Joining your Party", vec![Display::instructions(message)],
                    None, Bumper::Done, Offset::Center)
            })
    }

    pub fn album(party: Instance<Square>) -> Page {
        Page::watching((ContractWatch::new(party), ListWatch::<JoinRequest>::default()),
            |ctx: &mut Context, _: &Theme, (party, _): (Instance<Square>, _)|
                HeySquare::album_page(ctx, party))
    }

    pub fn album_page(ctx: &mut Context, party: Instance<Square>) -> PageType {
        let joining = ctx.air.instances::<JoinRequest>().list().into_values().any(|request| {
            let matches = {
                let data = request.pending();
                data.applicant == ctx.air.me() && data.inviter != data.applicant
                    && data.square == party.id()
            };
            matches && request.confirmed().is_none_or(|data| data.status == JoinStatus::Pending)
        });
        if joining {
            return PageType::display("Joining your Party", vec![Display::instructions(
                "Joining your Party…\nYou can return to Parties while it loads.",
            )], None, Bumper::Done, Offset::Center);
        }
        let data = party.pending();
        if !data.members.contains(&ctx.air.me()) {
            return PageType::display("Join this Party", vec![Display::instructions(
                "Ask someone for a Party invitation.",
            )], None, Bumper::Done, Offset::Center);
        }
        let header = Some((Icons::Info,
            Action::flow(Flow::new(vec![HeySquare::party_info(party.clone())]))));
        let bumper = Bumper::Footer(Footer::stack(Some("Upload"),
            HeySquare::add_photo(party.clone(), false).get(),
            Some(("Capture".into(), HeySquare::add_photo(party.clone(), true).get()))));
        if data.photos.is_empty() {
            return PageType::display(&data.title,
                vec![Display::image("artwork/empty-party", 320.0)], header, bumper, Offset::Center);
        }
        let mut items = Vec::new();
        let synced = party.confirmed().is_some_and(|saved|
            saved.photos.iter().map(|photo| photo.id).eq(data.photos.iter().map(|photo| photo.id)));
        if !synced {items.push(Display::instructions("Saving…"));}
        let photos = data.photos.iter().rev().map(|photo| {
            (photo.photo.clone(), Action::flow(Flow::new(vec![
                HeySquare::photo_view(party.clone(), photo.id),
            ])))
        }).collect();
        Gallery::album_page(&data.title, items, photos, header, bumper)
    }

    pub fn photo_view(party: Instance<Square>, id: Id) -> Page {
        Page::watching(ContractWatch::new(party),
            move |_: &mut Context, _: &Theme, party: Instance<Square>| {
                let photo = party.pending().photos.iter().find(|photo| photo.id == id).cloned();
                match photo {
                    Some(photo) => PageType::photo(photo.photo, Some((Icons::Messages,
                        Action::flow(Flow::new(vec![HeySquare::photo_comments(party, id)]))))),
                    None => PageType::display("Photo", vec![
                        Display::instructions("This photo was deleted."),
                    ], None, Bumper::None, Offset::Center),
                }
            })
    }

    pub fn photo_info(party: Instance<Square>, id: Id) -> Page {
        Page::watching((ContractWatch::new(party), ListWatch::<PublicProfile>::default()),
            move |ctx: &mut Context, _: &Theme, (party, _): (Instance<Square>, _)| {
                let photo = party.pending().photos.iter().find(|photo| photo.id == id).cloned();
                let Some(photo) = photo else {
                    return PageType::display("Photo info", vec![Display::table("Info",
                        vec![ValueItem::new("Status", "Deleted")], None,
                    )], None, Bumper::None, Offset::Start);
                };
                let share_party = party.clone();
                let share = Action::custom(move |ctx: &mut Context, _: &Theme| {
                    let data = share_party.pending();
                    if let Some(photo) = data.photos.iter().find(|photo| photo.id == id) {
                        ctx.hardware.share(&Data::Image(photo.photo.image()));
                    }
                });
                let mut actions = vec![ActionItem::new(share, "Share", Icons::Send)];
                let values = match photo.uploaded {
                    Some((author, uploaded_at)) => {
                        let username = PublicProfile::from_name(ctx, author)
                            .map(|profile| profile.pending().username.clone())
                            .unwrap_or_else(|| "Loading…".into());
                        if author == ctx.air.me() && party.pending().members.contains(&ctx.air.me()) {
                            let mut delete_party = party.clone();
                            let delete = Action::custom(move |ctx: &mut Context, theme: &Theme| {
                                let result = delete_party.send(SquareAction::DeletePhoto(id)).pending().clone();
                                match result {
                                    Ok(()) => {
                                        ctx.emit(NavigationEvent::Pop);
                                        ctx.emit(NavigationEvent::Pop);
                                        ctx.emit(NavigationEvent::Pop);
                                    }
                                    Err(error) => FormComplete::Error(error).run(ctx, theme),
                                }
                            });
                            actions.push(ActionItem::new(delete, "Delete", Icons::Delete));
                        }
                        actions.push(ActionItem::new(Action::flow(Flow::new(vec![
                            HeySquare::uploader_profile(author),
                        ])), "View profile", Icons::Profile));
                        vec![
                            ValueItem::new("Uploader", &username),
                            ValueItem::new("Date uploaded", &Timestamp::from_u64(uploaded_at).date()),
                        ]
                    }
                    None => vec![ValueItem::new("Uploader", "Unavailable"),
                        ValueItem::new("Date uploaded", "Unavailable")],
                };
                PageType::display("Photo info", vec![Display::table("Info", values, Some(actions))],
                    None, Bumper::None, Offset::Start)
            })
    }

    pub fn photo_comments(party: Instance<Square>, id: Id) -> Page {
        Page::watching((ContractWatch::new(party), ListWatch::<PublicProfile>::default()),
            move |ctx: &mut Context, theme: &Theme, (party, _): (Instance<Square>, _)| {
                let data = party.pending().clone();
                let Some(photo) = data.photos.iter().find(|photo| photo.id == id) else {
                    return PageType::display("Comments", vec![
                        Display::instructions("This photo was deleted."),
                    ], None, Bumper::None, Offset::Center);
                };
                if !data.members.contains(&ctx.air.me()) {
                    return PageType::display("Comments", vec![
                        Display::instructions("You are no longer in this party."),
                    ], None, Bumper::None, Offset::Center);
                }
                let messages = photo.comments.iter().map(|comment| {
                    let author = PublicProfile::from_name(ctx, comment.author)
                        .map(|profile| profile.pending().to_view())
                        .unwrap_or_else(|| ProfileView {
                            name: comment.author, username: "Loading…".into(),
                            pfp: AvatarContent::default(),
                        });
                    let on_click = match &comment.body {
                        MessageContent::Photo(photo) => Action::flow(Flow::new(vec![
                            Page::Static(Box::new(PageType::photo(photo.clone(), None))),
                        ])),
                        MessageContent::Video(video) => Gallery::comment_video_action(
                            party.clone(), comment.author, video.clone(),
                        ),
                        _ => Action::None,
                    };
                    MessageView {
                        body: comment.body.clone(), author,
                        timestamp: Timestamp::from_u64(comment.timestamp), status: None,
                        show_info: true, on_click: on_click.get(),
                    }
                }).collect::<Vec<_>>();
                let display = Display::room_messages(messages);
                let mut send_party = party.clone();
                let send_theme = theme.clone();
                let footer = Footer::input("Add a comment…", move |ctx: &mut Context, text: &mut String| {
                    if text.trim().is_empty() {return;}
                    HeySquare::send_comment(ctx, &send_theme, &mut send_party, id,
                        MessageContent::Text(text.clone()));
                }, |_: &mut Context, text: &mut String| text.trim().is_empty());
                let header = Some((Icons::Info,
                    Action::flow(Flow::new(vec![HeySquare::photo_info(party.clone(), id)]))));
                let mut page = PageType::display("Comments", vec![display], header,
                    Bumper::Footer(footer), Offset::Start);
                if let PageType::Content {identity, lifecycle, ..} = &mut page {
                    *identity = Some(format!("photo-comments:{}:{id}", party.id()));
                    *lifecycle = Some(Box::new(move |_: &mut Context, theme: &Theme,
                        _: Option<chk::NavFn>, _: usize| -> PageCallbacks {
                        let mut party = party.clone();
                        let theme = theme.clone();
                        let on_event = Box::new(move |ctx: &mut Context, _: &mut PageView, event: &dyn DynEvent| {
                            let send = event.downcast_ref::<SendEvent>();
                            let capture = event.downcast_ref::<MessageBarEvent>()
                                == Some(&MessageBarEvent::Capture);
                            if send.is_none() && !capture {return false;}
                            let data = party.pending();
                            if !data.members.contains(&ctx.air.me())
                                || !data.photos.iter().any(|photo| photo.id == id) {return true;}
                            drop(data);
                            if capture {
                                let camera = PageType::camera(|ctx: &mut Context, photo: Photo| {
                                    ctx.emit(NavigationEvent::reset_with_fn(move |ctx: &mut Context| {
                                        ctx.emit(AttachmentEvent(SendEvent::Photo(photo.clone())));
                                    }));
                                });
                                (Flow::new(vec![Page::Static(Box::new(camera))]).build(ctx, &theme))(
                                    ctx, &theme,
                                );
                                return true;
                            }
                            let body = match send.unwrap() {
                                SendEvent::Sticker(sticker) => MessageContent::Sticker(sticker.clone()),
                                SendEvent::Gif(gif) => MessageContent::Gif(gif.clone()),
                                SendEvent::Photo(photo) => MessageContent::Photo(photo.clone()),
                                SendEvent::Video(video) => {
                                    Gallery::comment_video(ctx, &theme, party.clone(), id, video.clone());
                                    return true;
                                }
                            };
                            HeySquare::send_comment(ctx, &theme, &mut party, id, body);
                            true
                        });
                        (Some(on_event), None, None)
                    }));
                }
                page
            })
    }

    pub fn uploader_profile(name: Name) -> Page {
        Page::watching(ListWatch::<PublicProfile>::default(),
            move |ctx: &mut Context, _: &Theme, _: Vec<Instance<PublicProfile>>| {
                let Some(profile) = PublicProfile::from_name(ctx, name) else {
                    return PageType::display("Profile", vec![
                        Display::instructions("Loading profile…"),
                    ], None, Bumper::None, Offset::Center);
                };
                let profile = profile.pending();
                let about = if profile.about.is_empty() {"No bio yet."} else {&profile.about};
                PageType::display(&profile.username, vec![
                    Display::avatar(profile.avatar.clone(), AvatarPurpose::None),
                    Display::cta("About me", None, about, vec![]),
                ], None, Bumper::None, Offset::Start)
            })
    }

    pub fn party_info(party: Instance<Square>) -> Page {
        Page::watching((ContractWatch::new(party), ListWatch::<PublicProfile>::default(),
            ListWatch::<JoinRequest>::default()),
            |ctx: &mut Context, theme: &Theme, (party, _, _): (Instance<Square>, _, _)| {
                let data = party.pending().clone();
                let active = data.members.contains(&ctx.air.me());
                let photo = data.photo.clone().unwrap_or_else(||
                    AvatarContent::image(theme.image("artwork/party-placeholder").unwrap()));
                let members = data.members.iter().map(|name| {
                    let (avatar, username) = PublicProfile::from_name(ctx, *name)
                        .map(|profile| {
                            let profile = profile.pending();
                            (profile.avatar.clone(), profile.username.clone())
                        }).unwrap_or_else(|| (AvatarContent::default(), "Loading…".into()));
                    let title = if *name == ctx.air.me() {
                        format!("{username} (You)")
                    } else {username};
                    ListItem::avatar(avatar, &title, "", None, None, false, None)
                }).collect();
                let mut display = vec![
                    Display::avatar(photo, AvatarPurpose::None),
                    Display::data_list("Members", None, members, active.then(|| vec![
                        ActionItem::new(HeySquare::leave_party_action(party.clone()),
                            "Leave party", Icons::Leave),
                    ])),
                ];
                if active {
                    let invitation = Square::invitation(&ctx.air, &party);
                    let request = invitation.publication(&ctx.air);
                    if request.confirmed().is_some_and(|data| data.status == JoinStatus::Ready) {
                        let link = invitation.url();
                        display.push(Display::cta("Invite", None, "", vec![
                            ActionItem::new(Action::share(&link), "Share link", Icons::Send),
                            ActionItem::new_with_active(Action::copy(&link), "Copy link", "Copied", Icons::Copy),
                            ActionItem::new(HeySquare::invite_action(party.clone()), "Show QR code", Icons::QrCode),
                        ]));
                    } else {
                        display.push(Display::instructions("Preparing invite…"));
                    }
                }
                PageType::display(&data.title, display,
                    active.then(|| (Icons::Edit, HeySquare::edit_party_action(party))),
                    Bumper::None, Offset::Start)
            })
    }

    pub fn leave_party_action(party: Instance<Square>) -> Action {
        Action::deferred_flow(move |_: &mut Context, theme: &Theme| {
            let data = party.pending().clone();
            let photo = data.photo.unwrap_or_else(||
                AvatarContent::image(theme.image("artwork/party-placeholder").unwrap()));
            let mut party = party.clone();
            let leave = Action::custom(move |ctx: &mut Context, theme: &Theme| {
                let result = party.send(SquareAction::Leave).pending().clone();
                match result {
                    Ok(()) => ctx.emit(NavigationEvent::root("Parties")),
                    Err(error) => FormComplete::Error(error).run(ctx, theme),
                }
            });
            Flow::new(vec![Page::Static(Box::new(PageType::display("Leave party", vec![
                Display::avatar(photo, AvatarPurpose::Custom {
                    icon: Icons::Leave, style: AvatarIconStyle::Danger,
                }),
                Display::confirmation_message(&format!("Leave {}?", data.title)),
            ], None, Bumper::double("Leave", leave, "Cancel", Action::None), Offset::Center)))])
        })
    }

    pub fn edit_party_action(party: Instance<Square>) -> Action {
        Action::deferred_flow(move |_: &mut Context, theme: &Theme| {
            Flow::new(vec![Page::Static(Box::new(HeySquare::edit_party(theme, party.clone())))])
        })
    }

    pub fn edit_party(theme: &Theme, mut party: Instance<Square>) -> PageType {
        let saved = party.pending().clone();
        let photo = saved.photo.clone().unwrap_or_else(||
            AvatarContent::image(theme.image("artwork/party-placeholder").unwrap()));
        let mut saved_photo = photo.clone();
        let mut saved_name = saved.title.clone();
        PageType::edit("Edit party", None, vec![
            FormItem::avatar_with_preset("photo", "Party photo", photo, Action::PickPhoto,
                |_: &mut Context, _: String| FormValidState::Valid),
            FormItem::text_with_preset("name", Uuid::new_v4(), "Party name", &saved.title, None,
                |_: &mut Context, name: String| {
                    if name.trim().is_empty() {
                        FormValidState::InvalidWithData("Enter a party name.".into())
                    } else if name.trim().chars().count() > 80 {
                        FormValidState::InvalidWithData("Use 80 characters or fewer.".into())
                    } else {FormValidState::Valid}
                }),
        ], vec![], Box::new(move |ctx: &mut Context, values: &FormValues| {
            if !party.pending().members.contains(&ctx.air.me()) {
                return FormComplete::Error("Join this party before making changes.".into());
            }
            if let Some(photo) = values.avatar("photo") && *photo != saved_photo {
                let result = party.send(SquareAction::SetPhoto(photo.clone())).pending().clone();
                if let Err(error) = result {return FormComplete::Error(error);}
                saved_photo = photo.clone();
            }
            if let Some(name) = values.text("name") && name.trim() != saved_name {
                let result = party.send(SquareAction::Rename(name.to_owned())).pending().clone();
                if let Err(error) = result {return FormComplete::Error(error);}
                saved_name = name.trim().to_owned();
            }
            FormComplete::None
        }))
    }

    pub fn invite_action(party: Instance<Square>) -> Action {
        Action::deferred_flow(move |ctx: &mut Context, _: &Theme| {
            let invitation = Square::invitation(&ctx.air, &party);
            let request = invitation.publication(&ctx.air);
            let link = invitation.url();
            Flow::new(vec![Page::watching((ContractWatch::new(party.clone()),
                ContractWatch::new(request)),
                move |ctx: &mut Context, _: &Theme, (party, request): (Instance<Square>, Instance<JoinRequest>)| {
                    let active = party.pending().members.contains(&ctx.air.me());
                    let ready = active && request.confirmed()
                        .is_some_and(|data| data.status == JoinStatus::Ready);
                    let display = if ready {Display::qr_code(&link, "Scan to join this Party.")}
                        else if active {Display::instructions("Preparing invite…")}
                        else {Display::instructions("Ask someone for a Party invitation.")};
                    let bumper = if ready {Bumper::custom("Share", Action::share(&link))}
                        else {Bumper::None};
                    PageType::display(&party.pending().title, vec![display], None, bumper, Offset::Center)
                })])
        })
    }

    pub fn add_photo(party: Instance<Square>, capture: bool) -> Action {
        Action::deferred_flow(move |_: &mut Context, theme: &Theme| {
            let theme = theme.clone();
            let mut party = party.clone();
            let id = Id::random();
            let on_capture = move |ctx: &mut Context, photo: Photo| {
                let result = party.send(SquareAction::SharePhoto {id, photo}).pending().clone();
                match result {
                    Ok(()) => {
                        ctx.emit(NavigationEvent::root("Parties"));
                        (Action::flow(Flow::new(vec![HeySquare::album(party.clone())])).get())(ctx, &theme);
                    }
                    Err(error) => FormComplete::Error(error).run(ctx, &theme),
                }
            };
            let page = if capture {Page::Static(Box::new(PageType::camera(on_capture)))}
                else {Gallery::pick(on_capture)};
            Flow::new(vec![page])
        })
    }

    fn send_comment(
        ctx: &mut Context, theme: &Theme, party: &mut Instance<Square>, photo: Id, body: MessageContent,
    ) {
        let receipt = party.send(SquareAction::AddCommentContent {photo, nonce: Id::random(), body});
        if let Err(error) = &*receipt.pending() {
            FormComplete::Error(error.clone()).run(ctx, theme);
            return;
        }
        FormComplete::pending(async move {
            match receipt.confirmed().await {
                Ok(()) => FormComplete::None,
                Err(error) => FormComplete::Error(error),
            }
        }).run(ctx, theme);
    }
}
