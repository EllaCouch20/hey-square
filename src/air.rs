use futures::future::{BoxFuture, select_all};
use pelican_chk::chk::{
    media::Media, messages::{ChatRoom, ChatRoomAction, GroupDetails, MessageContent},
    profile::{Profile, PublicProfile},
};
use pelican_chk::ramp::prism::{
    air::{Air, Contract, ContractDelivery, Id, Instance, Instances, Metadata, Name},
    service::Service,
};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use std::{cmp::Reverse, collections::{HashMap, HashSet}, fmt, future};

#[derive(Clone, Debug, Hash, Serialize, Deserialize)]
pub struct PartyPhoto {
    pub id: Id,
    pub photo: Media,
    pub uploaded: (Name, u64),
    pub chat_room: Id,
}
impl PartyPhoto {
    pub fn room_key(&self, party: Id) -> (Id, Id) {
        (self.chat_room, Id::hash(&("HeySquare.Photo.v3", party, self.id)))
    }
}

#[derive(Clone, Debug, Hash, Serialize, Deserialize)]
pub enum PartyAction {
    AddMember(Name),
    Rename(String),
    SetPhoto(Option<Media>),
    Leave,
    SharePhoto {id: Id, photo: Media, chat_room: Id},
    DeletePhoto(Id),
    Join {inviter: Name, token: Id},
}

#[derive(Clone, Hash, Serialize, Deserialize)]
pub struct Party {
    pub title: String,
    pub members: Vec<Name>,
    pub photos: Vec<PartyPhoto>,
    pub invite_token: Id,
    pub created_at: u64,
    pub photo: Option<Media>,
}
impl fmt::Debug for Party {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Party").field("title", &self.title)
            .field("members", &self.members).field("photos", &self.photos.len())
            .finish_non_exhaustive()
    }
}
impl Contract for Party {
    type Message = PartyAction;
    type Init = (String, Id);
    type Result = Result<(), String>;

    fn id() -> Id {Id::hash("org.ramp.hey-square.Party.v3")}

    fn init((title, invite_token): (String, Id), metadata: Metadata) -> Party {
        Party {
            title, members: vec![metadata.signer], photos: Vec::new(), invite_token,
            created_at: metadata.timestamp, photo: None,
        }
    }

    fn apply(&mut self, action: PartyAction, metadata: Metadata) -> Result<(), String> {
        if let PartyAction::Join {inviter, token} = action {
            if token != self.invite_token || !self.members.contains(&inviter) {
                return Err("This invitation is no longer available. Ask for a new join link.".into());
            }
            if !self.members.contains(&metadata.signer) {self.members.push(metadata.signer);}
            return Ok(());
        }
        if !self.members.contains(&metadata.signer) {
            return Err("Join this Party before making changes.".into());
        }
        match action {
            PartyAction::AddMember(name) => {
                if !self.members.contains(&name) {self.members.push(name);}
            }
            PartyAction::SharePhoto {id, photo, chat_room} => {
                if self.photos.iter().any(|stored| stored.id == id) {return Ok(());}
                if self.photos.iter().any(|stored| stored.chat_room == chat_room) {
                    return Err("This chat already belongs to another photo.".into());
                }
                if photo.bytes().len() > 10 * 1024 * 1024 {
                    return Err("Choose a photo smaller than 10 MB.".into());
                }
                if photo.bytes().first() != Some(&1) {return Err("Choose a photo.".into());}
                self.photos.push(PartyPhoto {
                    id, photo, uploaded: (metadata.signer, metadata.timestamp), chat_room,
                });
            }
            PartyAction::Rename(title) => {
                let title = title.trim();
                if title.is_empty() {return Err("Enter a party name.".into());}
                if title.chars().count() > 80 {return Err("Use 80 characters or fewer.".into());}
                self.title = title.into();
            }
            PartyAction::SetPhoto(photo) => {
                if let Some(photo) = &photo {
                    if photo.bytes().len() > 10 * 1024 * 1024 {
                        return Err("Choose a photo smaller than 10 MB.".into());
                    }
                    if photo.bytes().first() != Some(&1) {return Err("Choose a photo.".into());}
                }
                self.photo = photo;
            }
            PartyAction::Leave => self.members.retain(|name| *name != metadata.signer),
            PartyAction::DeletePhoto(id) => {
                let Some(index) = self.photos.iter().position(|photo| photo.id == id) else {
                    return Ok(());
                };
                if self.photos[index].uploaded.0 != metadata.signer {
                    return Err("Only the uploader can delete this photo for everyone.".into());
                }
                self.photos.remove(index);
            }
            PartyAction::Join {..} => unreachable!(),
        }
        Ok(())
    }
}
impl Party {
    pub fn create(air: &Air) -> Instance<Party> {
        let words: Vec<_> = include_str!("../resources/party-words.txt").lines().collect();
        let index = (Uuid::new_v4().as_u128() % words.len() as u128) as usize;
        let title = format!("{} Party", words[index]);
        let party = air.instances::<Party>().create((title, Id::random()));
        party.notify(true);
        Party::invitation(air, &party);
        party
    }

    pub fn invitation(air: &Air, party: &Instance<Party>) -> Invitation {
        let invitation = Invitation {
            inviter: air.me(), square: party.id(), token: party.pending().invite_token,
        };
        invitation.publication(air);
        invitation
    }

    pub fn start(air: &Air) {air.start::<JoinRequests>(());}

    pub fn share_photo(air: &Air, party: &mut Instance<Party>, photo: Media) -> Result<(), String> {
        let members = party.pending().members.clone();
        if !members.contains(&air.me()) {return Err("You are no longer in this party.".into());}
        if photo.bytes().len() > 10 * 1024 * 1024 {
            return Err("Choose a photo smaller than 10 MB.".into());
        }
        let id = Id::random();
        let room = air.instances::<ChatRoom>().create((
            Id::hash(&("HeySquare.Photo.v3", party.id(), id)),
            Some(GroupDetails {name: "Comments".into(), photo: None}),
            members.clone(), vec![], members.iter().map(|&name| (name, true)).collect(),
        ));
        party.send(PartyAction::SharePhoto {id, photo, chat_room: room.id()}).pending().clone()?;
        room.notify(!party.notifications_muted());
        for name in members {
            if name != air.me() {room.share(name);}
        }
        Ok(())
    }

    pub fn rooms(air: &Air) -> HashMap<(Id, Id), Instance<ChatRoom>> {
        let all = air.instances::<ChatRoom>().list();
        let mut rooms = HashMap::<(Id, Id), Instance<ChatRoom>>::new();
        for room in all.values() {
            let data = room.pending();
            if !data.is_group() || !(data.members.contains(&air.me()) || data.left == Some(air.me())) {
                continue;
            }
            let key = if let Some(root) = data.previous.first() {
                let Some(original) = all.get(root) else {continue;};
                (*root, original.pending().id)
            } else {(room.id(), data.id)};
            if rooms.get(&key).is_none_or(|current| {
                (data.previous.len(), Reverse(room.id()))
                    > (current.pending().previous.len(), Reverse(current.id()))
            }) {
                rooms.insert(key, room.clone());
            }
        }
        rooms.retain(|_, room| room.pending().members.contains(&air.me()));
        rooms
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Invitation {
    pub inviter: Name,
    pub square: Id,
    pub token: Id,
}
impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invitation").field("inviter", &self.inviter)
            .field("square", &self.square).finish_non_exhaustive()
    }
}
impl Invitation {
    pub fn url(&self, name: &str) -> String {
        format!(
            "https://therampstack.com/hey-square/join/#{}/{}/{}?name={}",
            self.inviter, self.square, self.token, utf8_percent_encode(name, NON_ALPHANUMERIC),
        )
    }

    pub fn parse(input: &str) -> Option<Invitation> {
        let input = input.trim();
        let input = if let Some(input) =
            input.strip_prefix("https://therampstack.com/hey-square/join/#") {
            let (input, encoded) = input.split_once("?name=")?;
            let name = percent_decode_str(encoded).decode_utf8().ok()?;
            if name.is_empty() || name.trim() != name || name.chars().count() > 80
                || utf8_percent_encode(&name, NON_ALPHANUMERIC).to_string() != encoded {
                return None;
            }
            input
        } else {input.strip_prefix("hey-square://join/")?};
        let mut parts = input.split('/');
        let inviter = parts.next()?;
        let square = parts.next()?;
        let token = parts.next()?;
        if parts.next().is_some() || inviter.len() != 66 || square.len() != 64 || token.len() != 64 {
            return None;
        }
        let invitation = Invitation {
            inviter: inviter.parse().ok()?, square: square.parse().ok()?, token: token.parse().ok()?,
        };
        (format!("{}/{}/{}", invitation.inviter, invitation.square, invitation.token) == input)
            .then_some(invitation)
    }

    pub fn join(&self, air: &Air) -> Instance<JoinRequest> {
        let requests = air.instances::<JoinRequest>();
        if let Some(request) = requests.list().into_values().find(|request| {
            let request = request.pending();
            request.applicant == air.me() && request.inviter == self.inviter
                && request.square == self.square && request.token == self.token
                && request.status == JoinStatus::Pending
        }) {
            air.start::<JoinDelivery>(request.clone());
            return request;
        }
        let request = requests.create((*self, Id::random()));
        air.start::<JoinDelivery>(request.clone());
        request
    }

    pub fn publication(&self, air: &Air) -> Instance<JoinRequest> {
        assert_eq!(self.inviter, air.me());
        let requests = air.instances::<JoinRequest>();
        let request = requests.list().into_values().filter(|request| {
            let data = request.pending();
            data.applicant == air.me() && data.inviter == self.inviter
                && data.square == self.square && data.token == self.token
                && matches!(data.status, JoinStatus::Pending | JoinStatus::Ready)
        }).max_by_key(|request| request.pending().status == JoinStatus::Ready)
            .unwrap_or_else(|| requests.create((*self, Id::random())));
        air.start::<JoinDelivery>(request.clone());
        request
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JoinStatus {Pending, Joined, Invalid, Ready}

#[derive(Clone, Hash, Serialize, Deserialize)]
pub struct JoinRequest {
    pub inviter: Name,
    pub applicant: Name,
    pub square: Id,
    pub status: JoinStatus,
    token: Id,
}
impl fmt::Debug for JoinRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinRequest").field("inviter", &self.inviter)
            .field("applicant", &self.applicant).field("square", &self.square)
            .field("status", &self.status).finish_non_exhaustive()
    }
}
impl Contract for JoinRequest {
    type Message = JoinStatus;
    type Init = (Invitation, Id);
    type Result = Result<(), String>;

    fn id() -> Id {Id::hash("org.ramp.hey-square.JoinRequest.v3")}

    fn init((invitation, _nonce): (Invitation, Id), metadata: Metadata) -> JoinRequest {
        JoinRequest {
            inviter: invitation.inviter, applicant: metadata.signer, square: invitation.square,
            token: invitation.token, status: JoinStatus::Pending,
        }
    }

    fn apply(&mut self, status: JoinStatus, metadata: Metadata) -> Result<(), String> {
        if metadata.signer != self.inviter && metadata.signer != self.applicant {
            return Err("Only the applicant or inviting member can complete this invitation.".into());
        }
        // Confirming Pending refreshes the stored status without reopening a completed request.
        if status == JoinStatus::Pending {return Ok(());}
        if status == JoinStatus::Ready && self.applicant != self.inviter {
            return Err("Only the publisher can prepare this invitation.".into());
        }
        if self.status != JoinStatus::Pending && self.status != status {
            return Err("This invitation has already been handled.".into());
        }
        self.status = status;
        Ok(())
    }
}
impl JoinRequest {
    pub fn permits(&self, party: &Party, responder: Name) -> bool {
        self.inviter == responder && party.members.contains(&responder)
            && party.invite_token == self.token
    }
}

struct JoinRequests {
    air: Air,
    requests: Instances<JoinRequest>,
    parties: Instances<Party>,
    memberships: HashMap<Id, (Instance<Party>, Vec<Name>)>,
    profiles: Instances<PublicProfile>,
    known_profiles: HashSet<Name>,
    rooms: Instances<ChatRoom>,
    known_rooms: HashSet<Id>,
}

impl Service for JoinRequests {
    type Init = ();
    type Predicate = Option<Instance<JoinRequest>>;

    async fn init(air: Air, _: ()) -> JoinRequests {
        let requests = air.instances::<JoinRequest>();
        let parties = air.instances::<Party>();
        for request in requests.list().into_values() {air.start::<JoinDelivery>(request);}
        let mut service = JoinRequests {
            profiles: air.instances::<PublicProfile>(), known_profiles: HashSet::new(),
            rooms: air.instances::<ChatRoom>(), known_rooms: HashSet::new(),
            air, requests, parties, memberships: HashMap::new(),
        };
        service.sync_members();
        service
    }

    async fn predicate(&mut self) -> Option<Instance<JoinRequest>> {
        let mut waits: Vec<BoxFuture<'_, Option<Instance<JoinRequest>>>> = vec![
            Box::pin(async {Some(self.requests.next().await)}),
            Box::pin(async {self.parties.next().await; None}),
            Box::pin(async {self.profiles.next().await; None}),
            Box::pin(async {self.rooms.next().await; None}),
        ];
        for (party, _) in self.memberships.values_mut() {
            waits.push(Box::pin(async {party.next_snapshot().await; None}));
        }
        select_all(waits).await.0
    }

    async fn handle(&mut self, request: Option<Instance<JoinRequest>>) {
        if let Some(request) = request {self.air.start::<JoinDelivery>(request);}
        else {self.sync_members();}
    }
}

impl JoinRequests {
    fn sync_members(&mut self) {
        let mut received = HashSet::new();
        for profile in self.profiles.list().into_values() {
            let data = profile.pending();
            if data.initialized && self.known_profiles.insert(data.name) {
                received.insert(data.name);
            }
        }
        let rooms = Party::rooms(&self.air);
        for (id, party) in self.parties.list() {
            let (party, previous) = self.memberships.entry(id).or_insert((party, Vec::new()));
            let Some(data) = party.confirmed() else {continue;};
            if !data.members.contains(&self.air.me()) {previous.clear(); continue;}
            if previous.is_empty() {
                if !party.notifications_enabled() && !party.notifications_muted() {party.notify(true);}
                Party::invitation(&self.air, party);
            }
            previous.retain(|name| data.members.contains(name));
            let added = data.members.iter().copied().filter(|name| !previous.contains(name))
                .collect::<Vec<_>>();
            for photo in &data.photos {
                let Some(room) = rooms.get(&photo.room_key(id)) else {continue;};
                let arrived = self.known_rooms.insert(room.id());
                if !arrived && added.is_empty() {continue;}
                if arrived {room.notify(!party.notifications_muted());}
                let chat = room.pending();
                let candidates = if arrived {&data.members} else {&added};
                let missing = candidates.iter().copied()
                    .filter(|name| !chat.members.contains(name)).collect::<Vec<_>>();
                if missing.is_empty() {continue;}
                if (room.id() != photo.chat_room || chat.left.is_some())
                    && let Some(original) = self.rooms.list().get(&photo.chat_room)
                {
                    for &member in &missing {original.share(member);}
                }
                if chat.left.is_some() {
                    // A CHK room is sealed after a departure. Continue its history with current members.
                    let mut history = chat.previous.clone();
                    history.push(room.id());
                    let next = self.rooms.create((
                        Id::random(), chat.group.clone(), data.members.clone(), history,
                        data.members.iter().map(|&name| (name, true)).collect(),
                    ));
                    room.notify(false);
                    next.notify(!party.notifications_muted());
                    for &member in &data.members {
                        if member != self.air.me() {next.share(member);}
                    }
                } else {
                    for message in &chat.messages {
                        if let MessageContent::Media(media) = &message.body {
                            Media::share(&self.air, *media, &missing);
                        }
                    }
                    drop(chat);
                    let mut room = room.clone();
                    for member in missing {
                        room.send(ChatRoomAction::AddMember(member));
                        room.share(member);
                    }
                }
            }
            if received.is_empty() && data.members == *previous {continue;}
            if !added.is_empty() {
                for &name in &added {
                    if name != self.air.me() && !self.known_profiles.contains(&name) {
                        Profile::for_air(&self.air, name);
                    }
                }
                PublicProfile::share_group(&self.air, &data.members, &added);
            }
            if !previous.is_empty() {
                let available = data.members.iter().copied()
                    .filter(|name| added.contains(name) || received.contains(name)).collect::<Vec<_>>();
                PublicProfile::share_group(&self.air, &available, previous);
            }
            previous.clone_from(&data.members);
        }
    }
}

struct JoinDelivery;
impl Service for JoinDelivery {
    type Init = Instance<JoinRequest>;
    type Predicate = ();

    async fn init(air: Air, mut request: Instance<JoinRequest>) -> JoinDelivery {
        while request.confirmed().is_none() {request.next().await;}
        if request.pending().applicant != air.me()
            || request.pending().status != JoinStatus::Pending {return JoinDelivery;}
        request.send(JoinStatus::Pending).confirmed().await.unwrap();
        let (inviter, applicant, target, token, status) = {
            let data = request.confirmed().unwrap();
            (data.inviter, data.applicant, data.square, data.token, data.status)
        };
        if applicant != air.me() || status != JoinStatus::Pending {return JoinDelivery;}
        if applicant == inviter {
            let mut parties = air.instances::<Party>();
            while !parties.list().contains_key(&target) {parties.next().await;}
            let party = parties.list().remove(&target).unwrap();
            if request.pending().permits(&party.pending(), inviter) {
                ContractDelivery::publish(party, inviter, token).await;
                request.send(JoinStatus::Ready).confirmed().await.unwrap();
            } else {
                request.send(JoinStatus::Invalid).confirmed().await.unwrap();
            }
            return JoinDelivery;
        }
        let mut party = ContractDelivery::receive_contract::<Party>(
            air.clone(), inviter, token, target,
        ).await;
        while party.confirmed().is_none() {party.next().await;}
        let rejoining = !party.pending().members.contains(&applicant);
        if party.send(PartyAction::Join {inviter, token}).confirmed().await.is_ok() {
            if rejoining {party.notify(true);}
            request.send(JoinStatus::Joined).confirmed().await.unwrap();
            Party::invitation(&air, &party);
        } else {
            request.send(JoinStatus::Invalid).confirmed().await.unwrap();
        }
        JoinDelivery
    }

    async fn predicate(&mut self) {future::pending::<()>().await;}
    async fn handle(&mut self, _: ()) {}
}
