use chrono::{DateTime, Local, Utc};
use pelican_chk::{
    chk::{
        *, media::Media, messages::ChatRoom,
        profile::{Block, Profile, ProfileAction, ProfileVisibility, PublicProfile},
    },
    include_dir,
};

use std::{io::Cursor, rc::Rc};

mod air;
use self::air::{Invitation, JoinRequest, JoinStatus, Party, PartyAction};

pelican_chk::run!(HeySquare);

#[derive(Default)]
pub struct HeySquare;

impl App for HeySquare {
    fn name() -> String {"Hey, Square!".into()}

    fn appearance() -> Appearance {Appearance::Dark(Color::from_hex("#FC2664", 255))}

    fn roots(&self, ctx: &Context) -> Vec<Root> {
        HeySquare::initialize_profile(ctx);
        Party::start(&ctx.air());
        vec![
            Root::general("Parties", "megaphone", false, HeySquare::home(ctx)),
            Root::general("Squares", "group", false, HeySquare::squares(ctx)),
            Root::identity("Profile", ctx.air().me(), false, HeySquare::profile_root(ctx)),
        ]
    }

    fn open_link(&self, url: &str) -> Option<Action> {
        Invitation::parse(url)?;
        let url = url.to_string();
        Some(Action::run("Join party", move |ctx| {
            HeySquare::join(ctx, &[Value::String(url.clone())])
        }))
    }
}

impl HeySquare {
    pub fn home(ctx: &Context) -> Activity {
        let placeholder = HeySquare::party_placeholder();
        Activity::view(
            Some(Action::open("Join", "link", HeySquare::join_form())),
            Some(Action::run("Create", |ctx| {
                Ok(Outcome::Open(HeySquare::album(ctx, Party::create(&ctx.air()).id())))
            })),
            Some(vec![ctx.air().instances::<Party>().watch_all()]),
            move |ctx| {
                let me = ctx.air().me();
                let mut parties = ctx.air().instances::<Party>().list().into_values()
                    .filter(|party| party.pending().members.contains(&me)).collect::<Vec<_>>();
                parties.sort_by_key(|party| std::cmp::Reverse(party.pending().created_at));
                let rows = parties.into_iter().map(|party| {
                    let data = party.pending();
                    let id = party.id();
                    ListItem {
                        id,
                        title: data.title.clone(),
                        subtitle: Some(match data.photos.len() {
                            1 => "1 photo".into(),
                            count => format!("{count} photos"),
                        }),
                        secondary: None,
                        visual: Some(Visual::Image(HeySquare::party_avatar(&data, &placeholder))),
                        badge: false,
                        flair: None,
                        action: Some(Action::run("Open", move |ctx| {
                            Ok(Outcome::Open(HeySquare::album(ctx, id)))
                        })),
                    }
                }).collect();
                ("Parties".into(), None, vec![Display::list(rows,
                    Some("You are not in any parties.\nGet started by joining or creating one.".into()))])
            },
        )
    }

    pub fn squares(ctx: &Context) -> Activity {
        Activity::view(
            Some(Action::open("New Square", "add_user", HeySquare::new_square(ctx, None))),
            None,
            Some(vec![
                ctx.air().instances::<Profile>().watch_all(),
                ctx.air().instances::<PublicProfile>().watch_all(),
                ctx.air().instances::<Block>().watch_all(),
            ]),
            |ctx| {
                let contacts = Profile::contact_items(ctx, HeySquare::uploader_profile);
                ("Squares".into(), None, vec![Display::list(HeySquare::square_rows(ctx, contacts),
                    Some("No Squares yet.\nAdd a friend or join a party to get started.".into()))])
            },
        )
    }

    pub fn member(ctx: &Context, name: Name) -> ListItem {
        ListItem {
            id: Id::hash(&name),
            title: HeySquare::display_name(ctx, name),
            subtitle: None, secondary: None, visual: Some(Visual::Identity(name)),
            badge: false, flair: None,
            action: Some(Action::run("View profile", move |ctx| {
                Ok(Outcome::Open(HeySquare::uploader_profile(ctx, name)))
            })),
        }
    }

    pub fn invitation_validator() -> ValidateFn {
        Rc::new(|value| {
            let Value::String(link) = value else {return Err("Use a Party invitation.".into());};
            Invitation::parse(link).map(|_| ())
                .ok_or_else(|| "Use a Hey, Square! Party invitation.".into())
        })
    }

    pub fn join_form() -> Activity {
        let scan = Activity::collect("Scan QR Code",
            vec![Get::scan_qr("", Some(HeySquare::invitation_validator()))], None,
            HeySquare::join);
        Activity::form(vec![("Join a Party".into(), vec![Item::Edit(Get::string(
            "Invitation", true,
            vec![Action::Paste, Action::open("Scan QR Code", "qr_code", scan)],
            Some(HeySquare::invitation_validator()),
        ), Value::String(String::new()))])], "Join", HeySquare::join)
    }

    pub fn join(ctx: &Context, values: &[Value]) -> Result<Outcome, String> {
        let Some(Value::String(link)) = values.first() else {
            return Err("Use a Hey, Square! Party invitation.".into());
        };
        let invitation = Invitation::parse(link)
            .ok_or_else(|| "Use a Hey, Square! Party invitation.".to_string())?;
        let air = ctx.air();
        if !air.instances::<Party>().list().get(&invitation.square)
            .is_some_and(|party| party.pending().members.contains(&air.me())) {
            invitation.join(&air);
        }
        Ok(Outcome::Open(HeySquare::album(ctx, invitation.square)))
    }

    pub fn party_info(ctx: &Context, party: Instance<Party>) -> Activity {
        let placeholder = HeySquare::party_placeholder();
        let default_photo = placeholder.clone();
        let editing = party.clone();
        let id = party.id();
        let title = party.pending().title.clone();
        Activity::view_and_edit(title, Some(vec![
            ctx.air().instances::<Party>().watch_instances(vec![id]),
            ctx.air().instances::<PublicProfile>().watch_all(),
            ctx.air().instances::<JoinRequest>().watch_all(),
        ]), move |ctx| {
            let data = editing.pending();
            if !data.members.contains(&ctx.air().me()) {
                return (None, vec![Item::Display(Display::text("You are no longer in this party."))]);
            }
            let muted = editing.notifications_muted();
            let (label, icon) = if muted {("Unmute party", "unmute")} else {("Mute party", "mute")};
            let mut actions = vec![(icon, Action::open(
                label, icon, HeySquare::mute_party(ctx, editing.clone(), muted, placeholder.clone()),
            ))];
            if HeySquare::can_leave(ctx, &editing) {
                actions.push(("leave", Action::open("Leave party", "leave",
                    HeySquare::leave_party(ctx, editing.clone(), placeholder.clone()))));
            }
            let adding = editing.clone();
            let mut invites = vec![("add", Action::run("Add Member", move |ctx| {
                if !adding.pending().members.contains(&ctx.air().me()) {
                    return Err("You are no longer in this party.".into());
                }
                Ok(Outcome::Push(HeySquare::add_member(ctx, adding.clone())))
            }))];
            let invitation = Invitation {inviter: ctx.air().me(), square: id, token: data.invite_token};
            if invitation.publication(&ctx.air()).confirmed()
                .is_some_and(|request| request.status == JoinStatus::Ready) {
                let sharing = editing.clone();
                invites.push(("qr_code", Action::run("Show QR Code", move |ctx| {
                    if !sharing.pending().members.contains(&ctx.air().me()) {
                        return Err("You are no longer in this party.".into());
                    }
                    Ok(Outcome::Push(HeySquare::invite(ctx, sharing.clone())))
                })));
            }
            let members = data.members.iter().map(|name| HeySquare::member(ctx, *name)).collect();
            let photo = HeySquare::party_avatar(&data, &placeholder);
            (None, vec![
                Item::Edit(Get::avatar("Party photo", "group", None), Some(photo).into()),
                Item::Display(Display::actions(actions)),
                Item::Edit(Get::string("Party name", true, vec![], Some(Rc::new(|value| {
                    if let Value::String(name) = value && name.trim().chars().count() > 80 {
                        return Err("Use 80 characters or fewer.".into());
                    }
                    Ok(())
                }))), data.title.clone().into()),
                Item::Display(Display::data_list("Members", "", members, invites)),
            ])
        }, move |ctx, values| {
            let saved = party.pending();
            if !saved.members.contains(&ctx.air().me()) {
                return Err("You are no longer in this party.".into());
            }
            if let Some(Value::Data(value)) = values.first() {
                let photo = match value {
                    Some(Data::Image(image)) if image != &default_photo => Some(image),
                    Some(Data::Image(_)) | None => None,
                    _ => return Err("Choose a party photo.".into()),
                };
                if photo != saved.photo.as_ref().and_then(Media::image).as_ref() {
                    let photo = photo.map(|image| Media::new(Data::Image(image.clone())));
                    party.clone().send(PartyAction::SetPhoto(photo)).pending().clone()?;
                }
            }
            if let Some(Value::String(title)) = values.get(1) && title.trim() != saved.title {
                party.clone().send(PartyAction::Rename(title.clone())).pending().clone()?;
            }
            Ok(())
        })
    }

    pub fn add_member(ctx: &Context, party: Instance<Party>) -> Activity {
        let contacts = Profile::selectable_contacts(ctx, &party.pending().members);
        let member = Get::select("Squares", HeySquare::square_rows(ctx, contacts), 1..=1, vec![
            Action::open("Add Square", "add_user", HeySquare::new_square(ctx, Some(party.clone()))),
        ]);
        Activity::form(
            vec![("Add Member".into(), vec![Item::Edit(member, Value::Select(vec![]))])], "Add",
            move |ctx, values| {
                let Some(name) = Profile::selected(ctx, values[0].select()).pop() else {
                    return Err("Choose a Square to add.".into());
                };
                HeySquare::validate_member(ctx, Some(&party), name)?;
                party.clone().send(PartyAction::AddMember(name)).pending().clone()?;
                party.share(name);
                Ok(Outcome::None)
            },
        )
    }

    pub fn invite(ctx: &Context, party: Instance<Party>) -> Activity {
        let data = party.pending();
        let link = Party::invitation(&ctx.air(), &party).url(&data.title);
        let title = data.title.clone();
        Activity::view(Some(Action::share_text(link.clone())), None, None,
            move |_| (title.clone(), None, vec![Display::qr_code(link.clone(), "")]))
    }

    pub fn can_leave(ctx: &Context, party: &Instance<Party>) -> bool {
        let me = ctx.air().me();
        party.pending().members.contains(&me)
            && !ctx.air().instances::<JoinRequest>().list().into_values().any(|request| {
                let data = request.pending();
                data.applicant == me && data.inviter != me && data.square == party.id()
                    && request.confirmed().is_none_or(|data| data.status == JoinStatus::Pending)
            })
    }

    pub fn mute_party(ctx: &Context, party: Instance<Party>, muted: bool, placeholder: Image) -> Activity {
        let (label, icon, tone) = match muted {
            true => ("Unmute", "unmute", Tone::Success),
            false => ("Mute", "mute", Tone::Danger),
        };
        let updating = party.clone();
        Activity::view(Some(Action::run(label, move |ctx| {
            if !updating.pending().members.contains(&ctx.air().me()) {
                return Err("You are no longer in this party.".into());
            }
            updating.notify(muted);
            let rooms = Party::rooms(&ctx.air());
            for photo in &updating.pending().photos {
                if let Some(room) = rooms.get(&photo.room_key(updating.id())) {room.notify(muted);}
            }
            Ok(Outcome::Back(1))
        })), Some(Action::Cancel), Some(vec![ctx.air().instances::<Party>().watch_instances(vec![party.id()])]),
            move |_| {
                let data = party.pending();
                (format!("{label} {}", data.title), None, vec![
                    Display::avatar(
                        Some(HeySquare::party_avatar(&data, &placeholder)), "group", Some((icon, tone)),
                    ),
                    Display::text(format!("Are you sure you want to {icon} {}?", data.title)),
                ])
            })
    }

    pub fn leave_party(ctx: &Context, party: Instance<Party>, placeholder: Image) -> Activity {
        let leaving = party.clone();
        Activity::view(Some(Action::run("Leave", move |ctx| {
            if !HeySquare::can_leave(ctx, &leaving) {
                return Err("This party is not ready to leave yet.".into());
            }
            leaving.clone().send(PartyAction::Leave).pending().clone()?;
            leaving.notify(false);
            let rooms = Party::rooms(&ctx.air());
            for photo in &leaving.pending().photos {
                if let Some(room) = rooms.get(&photo.room_key(leaving.id())) {
                    let chat = room.pending().clone();
                    chat.leave(ctx);
                }
            }
            Ok(Outcome::Back(3))
        })), Some(Action::Cancel), Some(vec![ctx.air().instances::<Party>().watch_instances(vec![party.id()])]),
            move |_| {
                let data = party.pending();
                ("Leave party".into(), None, vec![
                    Display::avatar(
                        Some(HeySquare::party_avatar(&data, &placeholder)), "group", Some(("leave", Tone::Danger)),
                    ),
                    Display::text(format!("Are you sure you want to leave {}?", data.title)),
                ])
            })
    }

    pub fn album(ctx: &Context, party_id: Id) -> Activity {
        Activity::view(
            Some(Action::run_async("Upload", move |ctx| async move {
                let air = ctx.air();
                let Some(mut party) = air.instances::<Party>().list().remove(&party_id) else {
                    return Ok(Outcome::None);
                };
                if !party.pending().members.contains(&air.me()) {
                    return Err("You are no longer in this party.".into());
                }
                let Ok(image) = ctx.hardware.pick::<Image>().get().await else {
                    return Ok(Outcome::None);
                };
                if ctx.air().me() != air.me() {return Ok(Outcome::None);}
                Party::share_photo(&air, &mut party, Media::new(Data::Image(image)))?;
                Ok(Outcome::None)
            })),
            Some(Action::run("Capture", move |ctx| {
                let Some(party) = ctx.air().instances::<Party>().list().remove(&party_id) else {
                    return Ok(Outcome::None);
                };
                if !party.pending().members.contains(&ctx.air().me()) {
                    return Err("You are no longer in this party.".into());
                }
                Ok(Outcome::Push(HeySquare::capture(party)))
            })),
            Some(vec![
                ctx.air().instances::<Party>().watch_instances(vec![party_id]),
                ctx.air().instances::<JoinRequest>().watch(move |request| request.square == party_id),
            ]),
            move |ctx| {
                let air = ctx.air();
                let Some(party) = air.instances::<Party>().list().remove(&party_id) else {
                    let invalid = air.instances::<JoinRequest>().list().into_values().any(|request| {
                        let request = request.pending();
                        request.square == party_id && request.applicant == air.me()
                            && request.status == JoinStatus::Invalid
                    });
                    return ("Party".into(), None, if invalid {
                        vec![Display::text("This invitation is no longer available. Ask for a new join link.")]
                    } else {vec![]});
                };
                let data = party.pending();
                if !data.members.contains(&air.me()) {
                    let joining = air.instances::<JoinRequest>().list().into_values().any(|request| {
                        let request = request.pending();
                        request.square == party_id && request.applicant == air.me()
                            && request.status == JoinStatus::Pending
                    });
                    if joining {return (data.title.clone(), None, vec![]);}
                    return (data.title.clone(), None, vec![Display::text("You are no longer in this party.")]);
                }
                let info = party.clone();
                let utility = Some(("info".into(), Action::run("Party info", move |ctx| {
                    Ok(Outcome::Push(HeySquare::party_info(ctx, info.clone())))
                }), false));
                if data.photos.is_empty() {
                    return (data.title.clone(), utility, vec![Display::list(
                        vec![], Some("No photos yet.\nUpload or capture a photo to get started.".into()),
                    )]);
                }
                let photos = data.photos.iter().rev().map(|photo| {
                    let Some(image) = photo.photo.image() else {
                        return Display::text("This photo is unavailable.");
                    };
                    let id = photo.id;
                    let party = party.clone();
                    Display::photo_action(image, Action::run("View photo", move |ctx| {
                        Ok(Outcome::Push(HeySquare::photo_view(ctx, party.clone(), id)))
                    }))
                }).collect();
                (data.title.clone(), utility, photos)
            },
        )
    }

    pub fn photo_view(ctx: &Context, party: Instance<Party>, id: Id) -> Activity {
        Activity::view(
            None, None,
            Some(vec![ctx.air().instances::<Party>().watch_instances(vec![party.id()])]),
            move |ctx| {
                let data = party.pending();
                if !data.members.contains(&ctx.air().me()) {
                    return ("Photo".into(), None, vec![Display::text("You are no longer in this party.")]);
                }
                let Some(photo) = data.photos.iter().find(|photo| photo.id == id) else {
                    return ("Photo".into(), None, vec![Display::text("This photo was deleted.")]);
                };
                let comments = party.clone();
                let key = photo.room_key(party.id());
                let utility = Some(("messages".into(), Action::run("Comments", move |ctx| {
                    let air = ctx.air();
                    let data = comments.pending();
                    if !data.members.contains(&air.me()) {
                        return Err("You are no longer in this party.".into());
                    }
                    if !data.photos.iter().any(|p| p.id == id && p.chat_room == key.0) {
                        return Err("This photo was deleted.".into());
                    }
                    let room = Party::rooms(&air).remove(&key)
                        .ok_or("Comments are still syncing. Try again shortly.")?;
                    Ok(Outcome::Push(HeySquare::comments(ctx, comments.clone(), id, room.id())))
                }), false));
                ("Photo".into(), utility, vec![photo.photo.image().map(Display::photo)
                    .unwrap_or_else(|| Display::text("This photo is unavailable."))])
            },
        )
    }

    pub fn photo_info(ctx: &Context, party: Instance<Party>, id: Id) -> Activity {
        Activity::view(
            None, None,
            Some(vec![
                ctx.air().instances::<Party>().watch_instances(vec![party.id()]),
                ctx.air().instances::<PublicProfile>().watch_all(),
            ]),
            move |ctx| {
                let data = party.pending();
                if !data.members.contains(&ctx.air().me()) {
                    return ("Photo info".into(), None, vec![Display::text("You are no longer in this party.")]);
                }
                let Some(photo) = data.photos.iter().find(|photo| photo.id == id) else {
                    return ("Photo info".into(), None, vec![Display::text("This photo was deleted.")]);
                };
                let (author, uploaded_at) = photo.uploaded;
                let mut actions = photo.photo.image().map(|image| ("send", Action::share_image(image)))
                    .into_iter().collect::<Vec<_>>();
                if author == ctx.air().me() {
                    let party = party.clone();
                    let key = photo.room_key(party.id());
                    actions.push(("delete", Action::run("Delete for everyone", move |ctx| {
                        party.clone().send(PartyAction::DeletePhoto(id)).pending().clone()?;
                        if let Some(room) = Party::rooms(&ctx.air()).get(&key) {room.notify(false);}
                        Ok(Outcome::Back(3))
                    })));
                }
                actions.push(("profile", Action::run("View profile", move |ctx| {
                    Ok(Outcome::Push(HeySquare::uploader_profile(ctx, author)))
                })));
                let values = vec![
                    ("Uploader".into(), HeySquare::display_name(ctx, author)),
                    ("Date uploaded".into(), HeySquare::date(uploaded_at)),
                ];
                ("Photo info".into(), None, vec![Display::table("Info", values, actions)])
            },
        )
    }

    pub fn comments(ctx: &Context, party: Instance<Party>, id: Id, room_id: Id) -> Activity {
        let room = ChatRoom::get(ctx, room_id);
        let root = room.previous.first().copied().unwrap_or(room_id);
        if !room.is_accepted(ctx) {
            room.respond(ctx, true);
            if party.notifications_muted() {room.instance(ctx).notify(false);}
        }
        room.mark_read(ctx);
        let info = party.clone();
        Activity::view_and_input(
            "Comments",
            move |_| {
                let info = info.clone();
                let utility = Some(("info".into(), Action::run("Photo info", move |ctx| {
                    Ok(Outcome::Push(HeySquare::photo_info(ctx, info.clone(), id)))
                }), false));
                (utility, vec![Display::messages(
                    room_id, MessageType::Channel, None, None, Some(Rc::new(move |ctx, message| {
                        Action::open("Message", "info", Activity::view(
                            None, None, Some(vec![ctx.air().instances::<ChatRoom>().watch_all()]),
                            move |ctx| {
                                let room = ChatRoom::get(ctx, room_id);
                                ("Message".into(), None, vec![
                                    Display::messages(room_id, MessageType::Channel,
                                        Some(vec![message.id]), None, None),
                                    Display::table("Info", room.message_info(ctx, &message), vec![]),
                                ])
                            },
                        ))
                    })),
                )])
            },
            "Message", vec![Action::PickImage, Action::TakePhoto, Action::PickVideo, Action::PickGif],
            move |ctx, value| {
                let data = party.pending();
                if !data.members.contains(&ctx.air().me()) {
                    return Err("You are no longer in this party.".into());
                }
                if !data.photos.iter().any(|photo| photo.id == id && photo.chat_room == root) {
                    return Err("This photo was deleted.".into());
                }
                let room = ChatRoom::get(ctx, room_id);
                if room.members.iter().any(|name| !data.members.contains(name)) {
                    return Err("Party membership is still syncing. Try again shortly.".into());
                }
                room.send_message(ctx, value)
            },
        )
    }

    pub fn initialize_profile(ctx: &Context) {
        if ctx.accounts.visibility() != ProfileVisibility::Public {return;}
        let air = ctx.air();
        if air.instances::<PublicProfile>().list().into_values()
            .any(|profile| profile.pending().name == air.me()) {return;}
        HeySquare::assign_character(&air);
    }

    pub fn profile_root(ctx: &Context) -> Activity {
        Activity::view_and_edit(
            "My Profile",
            Some(vec![HeySquare::watch_profile(&ctx.air(), ctx.accounts.visibility())]),
            |ctx| {
                let profile = Profile::me(ctx);
                let airname = profile.name.to_string();
                let utility = Some((
                    "accounts".into(),
                    Action::run("Profiles", |ctx| Ok(Outcome::Open(HeySquare::profiles_picker(ctx)))),
                    ctx.accounts.has_other_unread(ctx),
                ));
                (utility, vec![
                    Item::Edit(
                        Get::avatar("Avatar", "profile", Some("artwork/profiles")),
                        profile.avatar_image().into(),
                    ),
                    Item::Edit(Get::string("Username", true, Vec::new(), None), profile.username.into()),
                    Item::Edit(Get::string("About me", false, Vec::new(), None), profile.about.into()),
                    Item::Display(Display::data("AirName", airname.clone(), vec![
                        ("copy", Action::copy_text(airname.clone())),
                        ("qr_code", Action::open("Display QR code", "qr_code",
                            HeySquare::share_qr(profile.name))),
                        ("send", Action::share_text(airname)),
                        ("link", Action::run("Link to device", |ctx| {
                            let code = link::DeviceLink::offer(ctx, HeySquare::name());
                            Ok(Outcome::Open(Activity::view(None, None, None, move |_| (
                                "Link to device".into(), None,
                                vec![Display::qr_code(code.clone(), "Scan to link your profile.")],
                            ))))
                        })),
                    ])),
                ])
            },
            |ctx, values| Profile::save(ctx, ctx.air().me(), values),
        )
    }

    pub fn display_name(ctx: &Context, name: Name) -> String {
        let air = ctx.air();
        if name == air.me() {return format!("{} (You)", Profile::me(ctx).username);}
        PublicProfile::lookup(&air, name)
            .map(|profile| profile.pending().username.clone())
            .unwrap_or_else(|| Profile::short_name(name))
    }

    pub fn uploader_profile(ctx: &Context, name: Name) -> Activity {
        if name == ctx.air().me() {return HeySquare::profile_root(ctx);}
        Activity::view(
            None, None,
            Some(vec![ctx.air().instances::<PublicProfile>()
                .watch(move |profile| profile.name == name)]),
            move |ctx| {
                let profile = PublicProfile::lookup(&ctx.air(), name)
                    .map(|profile| profile.pending().clone());
                let title = profile.as_ref().map(|profile| profile.username.clone())
                    .unwrap_or_else(|| Profile::short_name(name));
                let avatar = profile.as_ref().and_then(|profile| profile.avatar.as_ref())
                    .and_then(Media::image);
                let about = profile.as_ref().map_or("", |profile| profile.about.as_str());
                let airname = name.to_string();
                (title, None, vec![
                    Display::avatar(avatar, "profile", None),
                    Display::data("About me", if about.is_empty() {"No bio yet."} else {about}, vec![]),
                    Display::data("AirName", airname.clone(), vec![
                        ("copy", Action::copy_text(airname)),
                        ("qr_code", Action::open("Display QR code", "qr_code", HeySquare::share_qr(name))),
                    ]),
                ])
            },
        )
    }

    fn party_placeholder() -> Image {
        Image::read(Cursor::new(include_bytes!("../resources/artwork/party-placeholder.png"))).unwrap()
    }

    fn party_avatar(party: &Party, placeholder: &Image) -> Image {
        party.photo.as_ref().and_then(Media::image).unwrap_or_else(|| placeholder.clone())
    }

    fn square_rows(ctx: &Context, mut contacts: Vec<ListItem>) -> Vec<ListItem> {
        for contact in &mut contacts {
            if let Some(Visual::Identity(name)) = &contact.visual && !Profile::is_public(ctx, *name) {
                contact.title = Profile::short_name(*name);
                contact.subtitle = None;
            }
        }
        contacts.sort_by_cached_key(|row| (row.title.to_lowercase(), row.id));
        contacts
    }

    fn new_square(ctx: &Context, party: Option<Instance<Party>>) -> Activity {
        let checking = party.clone();
        let account = ctx.clone();
        let validate: ValidateFn = Rc::new(move |value| {
            HeySquare::member_name(&account, checking.as_ref(), value).map(|_| ())
        });
        let scan = Activity::collect(
            "Scan AirName", vec![Get::scan_qr("", Some(validate.clone()))], None,
            |_, _| Ok(Outcome::None),
        );
        let input = Get::string("AirName", true, vec![
            Action::Paste, Action::open("Scan QR Code", "qr_code", scan),
        ], Some(validate));
        let (title, submit) = if party.is_some() {("Add Square", "Select")} else {("New Square", "Add")};
        Activity::form(
            vec![(title.into(), vec![Item::Edit(input, Value::String(String::new()))])], submit,
            move |ctx, values| {
                let name = HeySquare::member_name(ctx, party.as_ref(), &values[0])?;
                Profile::get(ctx, name);
                if party.is_some() {
                    return Ok(Outcome::Select(HeySquare::member(ctx, name)));
                }
                Ok(Outcome::Open(HeySquare::uploader_profile(ctx, name)))
            },
        )
    }

    fn member_name(ctx: &Context, party: Option<&Instance<Party>>, value: &Value) -> Result<Name, String> {
        let Value::String(input) = value else {return Err("Enter an AirName.".into());};
        let name = input.trim().parse().map_err(|_| "Enter a valid AirName.")?;
        HeySquare::validate_member(ctx, party, name)?;
        Ok(name)
    }

    fn validate_member(ctx: &Context, party: Option<&Instance<Party>>, name: Name) -> Result<(), String> {
        let air = ctx.air();
        if let Some(party) = party {
            let data = party.pending();
            if !data.members.contains(&air.me()) {return Err("You are no longer in this party.".into());}
            if data.members.contains(&name) {return Err("Already in this party.".into());}
        }
        Profile::validate_contact(ctx, name)?;
        if Block::blocked(&air, air.me(), name) {
            return Err("Unblock this person before adding them.".into());
        }
        Ok(())
    }

    fn capture(party: Instance<Party>) -> Activity {
        Activity::view_and_input(
            "Capture", |_| (None, vec![]), "Add a photo", vec![Action::TakePhoto],
            move |ctx, value| {
                let Value::Data(Some(Data::Image(image))) = value else {
                    return Err("Choose or capture a photo.".into());
                };
                Party::share_photo(&ctx.air(), &mut party.clone(), Media::new(Data::Image(image.clone())))
            },
        )
    }

    fn date(timestamp: u64) -> String {
        DateTime::<Utc>::from_timestamp_nanos(timestamp.try_into().unwrap())
            .with_timezone(&Local).format("%b %-d, %Y").to_string()
    }

    fn assign_character(air: &Air) {
        let assets = include_dir::include_dir!("$CARGO_MANIFEST_DIR/resources/artwork/profiles");
        let characters = assets.files().filter(|file| {
            file.path().extension().is_some_and(|extension| extension == "png")
        }).collect::<Vec<_>>();
        let index = u32::from_str_radix(&Id::random().to_string()[..8], 16).unwrap() as usize
            % characters.len();
        let image = Image::read(Cursor::new(characters[index].contents())).unwrap();
        PublicProfile::own(air).send(ProfileAction::ChangeAvatar(Some(
            Media::new(Data::Image(image)),
        )));
    }

    fn watch_profile(air: &Air, visibility: ProfileVisibility) -> InstanceWatch {
        match visibility {
            ProfileVisibility::Public => air.instances::<PublicProfile>()
                .watch_instances(vec![PublicProfile::own(air).id()]),
            ProfileVisibility::Private => air.instances::<Profile>()
                .watch_instances(vec![Profile::open(air, air.me()).id()]),
        }
    }

    fn share_qr(name: Name) -> Activity {
        Activity::view(None, None, None, move |_| ("Share AirName".into(), None, vec![
            Display::qr_code(name.to_string(), "Scan to share this AirName."),
        ]))
    }

    fn profiles_picker(ctx: &Context) -> Activity {
        let instances = ctx.accounts.profiles().iter().flat_map(|account| {
            let air = ctx.air_for(account);
            [
                HeySquare::watch_profile(&air, account.visibility),
                air.instances::<ChatRoom>().watch_all(),
            ]
        }).collect();
        Activity::view(
            Some(Action::run("Create", |ctx| {
                ctx.accounts.create(ctx, ProfileVisibility::Public);
                HeySquare::assign_character(&ctx.air());
                Ok(Outcome::None)
            })),
            Some(Action::open("Link", "link", HeySquare::scan_device_link())),
            Some(instances),
            |ctx| {
                let profiles = ctx.accounts.profiles();
                let mut items = ctx.accounts.profile_items(ctx);
                for (index, item) in items.iter_mut().enumerate() {
                    item.subtitle = Some(Profile::short_name(ctx.air_for(&profiles[index]).me()));
                    if item.action.is_some() {
                        item.action = Some(Action::open(
                            "Switch profile", "profile", HeySquare::switch_profile(index),
                        ));
                    }
                }
                ("Profiles".into(), None, vec![Display::list(items, None)])
            },
        )
    }

    fn switch_profile(index: usize) -> Activity {
        Activity::view(
            Some(Action::run("Switch", move |ctx| {
                ctx.accounts.switch(index, &ctx.hardware);
                Ok(Outcome::None)
            })),
            Some(Action::Cancel), None,
            move |ctx| {
                let air = ctx.air_for(&ctx.accounts.profiles()[index]);
                let profile = Profile::for_air(&air, air.me());
                ("Switch profile".into(), None, vec![
                    Display::avatar(profile.avatar_image(), "profile", Some(("change_user", Tone::Success))),
                    Display::text(format!("Switch to {}", profile.username)),
                ])
            },
        )
    }

    fn scan_device_link() -> Activity {
        Activity::collect(
            "Link to device", vec![Get::scan_qr("", None)],
            Some("Scan the Link to device code shown in My Profile on your other device.".into()),
            |ctx, values| {
                let Value::String(code) = &values[0] else {
                    return Err("Scan a valid Link to device QR code.".into());
                };
                link::DeviceLink::receive(ctx, code, HeySquare::name())?;
                Ok(Outcome::None)
            },
        )
    }
}
