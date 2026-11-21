use chk::design_system::{AvatarContent, MessageContent, Photo};
use chk::messages::Message;
use chk::Invitations;
use ramp::prism::{
    air::{Air, Contract, Id, Instance, Instances, Metadata, Name},
    service::Service,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use std::{fmt, future, hash::{Hash, Hasher}};

#[derive(Clone, Debug)]
pub struct SquarePhoto {
    pub id: Id,
    pub photo: Photo,
    pub uploaded: Option<(Name, u64)>,
    pub comments: Vec<Message>,
}
impl Hash for SquarePhoto {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
        self.photo.hash(state);
        if let Some(uploaded) = self.uploaded {uploaded.hash(state);}
        if !self.comments.is_empty() {self.comments.hash(state);}
    }
}
impl Serialize for SquarePhoto {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.comments.is_empty() {
            return ("PhotoComments.v1", (self.id, &self.photo, self.uploaded, &self.comments))
                .serialize(serializer);
        }
        match self.uploaded {
            None => (self.id, &self.photo).serialize(serializer),
            Some((author, timestamp)) => ("", (self.id, &self.photo, author, timestamp))
                .serialize(serializer),
        }
    }
}
impl<'de> Deserialize<'de> for SquarePhoto {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<SquarePhoto, D::Error> {
        deserializer.deserialize_tuple(2, SquarePhotoVisitor)
    }
}

#[derive(Clone, Debug, Hash, Serialize, Deserialize)]
pub enum SquareAction {
    AddMember(Name),
    AddPhoto {id: Id, photo: Photo},
    Rename(String),
    SetPhoto(AvatarContent),
    Leave,
    SharePhoto {id: Id, photo: Photo},
    DeletePhoto(Id),
    Join {inviter: Name, token: Id},
    AddComment {photo: Id, nonce: Id, text: String},
    AddCommentContent {photo: Id, nonce: Id, body: MessageContent},
}

#[derive(Clone)]
pub struct Square {
    pub title: String,
    pub members: Vec<Name>,
    pub photos: Vec<SquarePhoto>,
    pub invite_token: Id,
    pub created_at: u64,
    pub photo: Option<AvatarContent>,
}
impl fmt::Debug for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Square").field("title", &self.title)
            .field("members", &self.members).field("photos", &self.photos.len())
            .finish_non_exhaustive()
    }
}
impl Hash for Square {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.title.hash(state);
        self.members.hash(state);
        self.photos.hash(state);
        self.invite_token.hash(state);
        self.created_at.hash(state);
        if let Some(photo) = &self.photo {photo.hash(state);}
    }
}
impl Serialize for Square {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &self.photo {
            None => (&self.title, &self.members, &self.photos, self.invite_token, self.created_at)
                .serialize(serializer),
            Some(photo) => ("", (&self.title, &self.members, photo), &self.photos,
                self.invite_token, self.created_at).serialize(serializer),
        }
    }
}
impl<'de> Deserialize<'de> for Square {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Square, D::Error> {
        deserializer.deserialize_tuple(5, SquareVisitor)
    }
}
impl Contract for Square {
    type Message = SquareAction;
    type Init = (String, Id);
    type Result = Result<(), String>;

    fn id() -> Id {Id::hash("org.ramp.hey-square.Party.v1")}

    fn init((title, invite_token): (String, Id), metadata: Metadata) -> Square {
        Square {
            title, members: vec![metadata.signer], photos: Vec::new(), invite_token,
            created_at: metadata.timestamp, photo: None,
        }
    }

    fn apply(&mut self, action: SquareAction, metadata: Metadata) -> Result<(), String> {
        if let SquareAction::Join {inviter, token} = action {
            if token != self.invite_token || !self.members.contains(&inviter) {
                return Err("This invitation is no longer available. Ask for a new join link.".into());
            }
            if !self.members.contains(&metadata.signer) {self.members.push(metadata.signer);}
            return Ok(());
        }
        if !self.members.contains(&metadata.signer) {
            return Err("Join this Party before making changes.".into());
        }
        let uploaded = matches!(&action, SquareAction::SharePhoto {..})
            .then_some((metadata.signer, metadata.timestamp));
        match action {
            SquareAction::AddMember(name) => {
                if !self.members.contains(&name) {self.members.push(name);}
            }
            SquareAction::AddPhoto {id, photo} | SquareAction::SharePhoto {id, photo} => {
                if self.photos.iter().any(|stored| stored.id == id) {return Ok(());}
                if photo.jpeg().len() > 10 * 1024 * 1024 {
                    return Err("Choose a photo smaller than 10 MB.".into());
                }
                self.photos.push(SquarePhoto {id, photo, uploaded, comments: Vec::new()});
            }
            SquareAction::Rename(title) => {
                let title = title.trim();
                if title.is_empty() {return Err("Enter a party name.".into());}
                if title.chars().count() > 80 {return Err("Use 80 characters or fewer.".into());}
                self.title = title.into();
            }
            SquareAction::SetPhoto(photo) => self.photo = Some(photo),
            SquareAction::Leave => self.members.retain(|name| *name != metadata.signer),
            SquareAction::DeletePhoto(id) => {
                let Some(index) = self.photos.iter().position(|photo| photo.id == id) else {
                    return Ok(());
                };
                if self.photos[index].uploaded.map(|(author, _)| author) != Some(metadata.signer) {
                    return Err("Only the uploader can delete this photo for everyone.".into());
                }
                self.photos.remove(index);
            }
            SquareAction::Join {..} => unreachable!(),
            SquareAction::AddComment {photo, nonce, text} => {
                return self.add_comment(photo, nonce, MessageContent::Text(text), metadata);
            }
            SquareAction::AddCommentContent {photo, nonce, body} => {
                return self.add_comment(photo, nonce, body, metadata);
            }
        }
        Ok(())
    }
}
impl Square {
    pub fn create(air: &Air) -> Instance<Square> {
        let words: Vec<_> = include_str!("../resources/party-words.txt").lines().collect();
        let index = (Uuid::new_v4().as_u128() % words.len() as u128) as usize;
        let title = format!("{} Party", words[index]);
        let square = air.instances::<Square>().create((title, Id::random()));
        Square::invitation(air, &square);
        square
    }

    pub fn invitation(air: &Air, square: &Instance<Square>) -> Invitation {
        let invitation = Invitation {
            inviter: air.me(), square: square.id(), token: square.pending().invite_token,
        };
        invitation.publication(air);
        invitation
    }

    pub fn start(air: &Air) {air.start::<JoinRequests>(());}

    fn add_comment(&mut self, photo: Id, nonce: Id, mut body: MessageContent, metadata: Metadata) -> Result<(), String> {
        let Some(photo) = self.photos.iter_mut().find(|stored| stored.id == photo) else {
            return Err("This photo is no longer available.".into());
        };
        if matches!(body, MessageContent::System(_)) {
            return Err("System messages cannot be added as comments.".into());
        }
        let id = Id::hash(&(photo.id, metadata.signer, nonce));
        if photo.comments.iter().any(|comment| comment.id == id) {return Ok(());}
        if let MessageContent::Text(text) = &mut body {
            let trimmed = text.trim();
            if trimmed.is_empty() {return Err("Enter a comment.".into());}
            if trimmed.chars().count() > 4000 {
                return Err("Use 4,000 characters or fewer.".into());
            }
            *text = trimmed.into();
        }
        photo.comments.push(Message {
            body, author: metadata.signer, timestamp: metadata.timestamp,
            hidden_from: Vec::new(), id,
        });
        Ok(())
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
    pub fn url(&self) -> String {
        format!("hey-square://join/{}/{}/{}", self.inviter, self.square, self.token)
    }

    pub fn parse(input: &str) -> Option<Invitation> {
        let input = input.trim().strip_prefix("hey-square://join/")?;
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
        (invitation.url() == format!("hey-square://join/{input}")).then_some(invitation)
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

    fn id() -> Id {Id::hash("org.ramp.hey-square.JoinRequest.v1")}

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
    pub fn permits(&self, square: &Square, responder: Name) -> bool {
        self.inviter == responder && square.members.contains(&responder)
            && square.invite_token == self.token
    }
}

// Distinct markers preserve old two-field photo boundaries and cached AIR state hashes.
struct SquarePhotoVisitor;
impl<'de> serde::de::Visitor<'de> for SquarePhotoVisitor {
    type Value = SquarePhoto;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {f.write_str("a party photo")}

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<SquarePhoto, A::Error> {
        let id: String = seq.next_element()?
            .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
        if id == "PhotoComments.v1" {
            let (id, photo, uploaded, comments) = seq.next_element()?
                .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
            Ok(SquarePhoto {id, photo, uploaded, comments})
        } else if id.is_empty() {
            let (id, photo, author, timestamp) = seq.next_element()?
                .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
            Ok(SquarePhoto {id, photo, uploaded: Some((author, timestamp)), comments: Vec::new()})
        } else {
            let id = id.parse().map_err(serde::de::Error::custom)?;
            let photo = seq.next_element()?
                .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
            Ok(SquarePhoto {id, photo, uploaded: None, comments: Vec::new()})
        }
    }
}

// Existing titles are nonempty. An empty title marks photo metadata while keeping
// each cached party inside its original five-field boundary in AIR's cache.
struct SquareVisitor;
impl<'de> serde::de::Visitor<'de> for SquareVisitor {
    type Value = Square;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {f.write_str("a party")}

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Square, A::Error> {
        let title: String = seq.next_element()?
            .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
        let (title, members, photo) = if title.is_empty() {
            let (title, members, photo) = seq.next_element::<(String, Vec<Name>, AvatarContent)>()?
                .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
            (title, members, Some(photo))
        } else {
            let members = seq.next_element()?
                .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
            (title, members, None)
        };
        let photos = seq.next_element()?
            .ok_or_else(|| serde::de::Error::invalid_length(2, &self))?;
        let invite_token = seq.next_element()?
            .ok_or_else(|| serde::de::Error::invalid_length(3, &self))?;
        let created_at = seq.next_element()?
            .ok_or_else(|| serde::de::Error::invalid_length(4, &self))?;
        Ok(Square {title, members, photos, invite_token, created_at, photo})
    }
}

struct JoinRequests(Instances<JoinRequest>, Air);
impl Service for JoinRequests {
    type Init = ();
    type Predicate = Instance<JoinRequest>;

    async fn init(air: Air, _: ()) -> JoinRequests {
        let requests = air.instances::<JoinRequest>();
        for square in air.instances::<Square>().list().into_values() {
            if square.pending().members.contains(&air.me()) {Square::invitation(&air, &square);}
        }
        for request in requests.list().into_values() {air.start::<JoinDelivery>(request);}
        JoinRequests(requests, air)
    }

    async fn predicate(&mut self) -> Instance<JoinRequest> {self.0.next().await}

    async fn handle(&mut self, request: Instance<JoinRequest>) {
        self.1.start::<JoinDelivery>(request);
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
            let mut parties = air.instances::<Square>();
            let square = loop {
                if let Some(square) = parties.list().remove(&target) {break square;}
                parties.next().await;
            };
            if request.pending().permits(&square.pending(), inviter) {
                Invitations::<Invitation>::publish(square, inviter, token).await;
                request.send(JoinStatus::Ready).confirmed().await.unwrap();
            } else {
                request.send(JoinStatus::Invalid).confirmed().await.unwrap();
            }
            return JoinDelivery;
        }
        let mut square = Invitations::<Invitation>::receive_contract::<Square>(
            air.clone(), inviter, token, target,
        ).await;
        while square.confirmed().is_none() {square.next().await;}
        if square.send(SquareAction::Join {inviter, token}).confirmed().await.is_ok() {
            request.send(JoinStatus::Joined).confirmed().await.unwrap();
            Square::invitation(&air, &square);
        } else {
            request.send(JoinStatus::Invalid).confirmed().await.unwrap();
        }
        JoinDelivery
    }

    async fn predicate(&mut self) {future::pending::<()>().await;}
    async fn handle(&mut self, _: ()) {}
}
