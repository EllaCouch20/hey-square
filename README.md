# Hey, Square!

**Be there or be square.**

A minimal native photo-sharing app using CHK and AIR, based on Orange's setup.

- A public profile with a username, photo, and About me, including two wonky-square
  characters to choose from.
- A **Squares** tab lists people in your current parties once each. Tap a person
  to view their public profile; the list updates as party membership changes.
- Create a **Party** with an automatically generated animal or food name.
- Show its QR code with one Share button, or share/copy the link from Party info.
- Join by scanning a QR code, pasting a link, or opening an app link.
- Open a Party's info page to see its photo, members, and invite options, with the
  Party name in the header. Its edit icon opens the name/photo editor.
- Leave a Party from its member section using Orange's Leave/Cancel confirmation flow.
- Use the album's **Upload** and **Capture** bumper buttons to open the photo
  library or in-app camera directly. Albums have four columns and mountain
  placeholders while photos decode in the background.
- Tap a photo to see the whole image against black, with controls above it.
- The photo's message-bubble icon opens Comments; the Comments header's info icon
  opens Photo info. Empty comment threads show only the composer.
- Photo info contains one data item with uploader and upload date. Its actions are
  **Share**, **Delete for everyone** for the uploader, and **View profile**.
  Sharing opens the system sheet with **Save Image** on iPhone or **Add to Photos**
  on Mac. The uploader's separate profile page shows their username, photo, and About me.
- Each photo has a Comments page with room-style messages showing public avatars,
  usernames, and timestamps. Its message bar supports text, emoji, GIFs, stickers,
  photo and video uploads, and camera captures. Attachments stay in the composer
  until Send is tapped; photos and videos can be opened from the thread.

The supplied wordmark has extra space between the logo and lettering, and the app
icon has more black space around the square and rounded outer corners. The app uses a dark theme with the
pink from the logo (`#FC2664`) as its brand color. It starts empty.
Interface icons use a custom set of wonky SVG drawings: a party popper for Parties,
a square character for Squares, and rounded, slightly uneven controls throughout
the app. The drawings are inset within their icon boxes for extra breathing room.
The existing artwork wrapper swaps their drawings while retaining CHK/Pelican's
layout, hit areas, clipping, and interaction colors. Shared default icons are unchanged.

## Run

Keep this checkout in the existing Ramp workspace beside its dependencies.
Use the existing AIR dependency. Do not change crates below PTSD, including
Prism, RAMP, AIR, or AIR servers, for this app's features.

```sh
cd hey-square
cargo check --locked
cargo piston dev macos
```

For an iPhone with the existing Piston signing setup:

```sh
cargo piston dev ios
```

The bundle identifier is `org.ramp.hey-square`. Provisioning for this new app may
be needed. Orange's credentials, notification configuration, TestFlight app, and
cached data were not copied. CHK and Pelican's photo layout was updated with
permission to keep controls outside the image; camera and video layouts are unchanged.

## How it works

CHK supplies the profile editor, navigation, forms, validation, contract watches,
photo viewing, QR generation/scanning, clipboard, and sharing. The app adds an AIR
Party contract and a square photo grid. Photos use CHK/PTSD's existing JPEG format
with a 1600-pixel longest edge. Saving exports this shared photo representation.
The camera route reuses CHK's capture of the latest camera frame and normal JPEG encoding.

Hey Square opts into CHK's separate `PublicProfile`: anyone who knows an owner's
AIR identity can read their username, avatar, and About me without joining a party.
Only the owner can change those fields. Published profiles remain readable from
AIR storage while the owner is offline, including a reader's first lookup. CHK
publishes and discovers profile references using existing AIR inbox APIs, then
authenticates the profile before sharing it into the reader's normal catalog.
Public-profile sharing stays separate from private party invitations.
Existing private profiles, including Orange's, are not converted
or published; the new public profile starts independently.

New photos store their uploader's AIR identity and signed upload timestamp.
Existing cached photos predate these fields, so their info page marks uploader/date
as unavailable. Their photos and existing signed actions remain readable and unchanged.
Only the recorded uploader who is still a party member can delete a photo for everyone;
photos without recorded ownership do not offer deletion. Open viewers and info pages
refresh when a photo is deleted.

Comments reuse CHK's `Message` data and Pelican's existing room rendering. They are
stored inside their photo in the shared party contract, so new members receive
the same thread without another invitation or channel. Only current party members
can comment; author and timestamp come from signed AIR metadata. Deleting a photo
removes its comments, and later attempts to comment on it are rejected. Photos
without comments keep their previous serialized form and hashes. The comments page
uses CHK's stable page identity to preserve drafts through incoming updates.
Media comments reuse CHK's existing message content and composer. Video clips use
existing AIR storage and a private mailbox derived from the party's invite token
and the clip's content hash. A video comment is posted after its clip is available
through that mailbox, so later members can load it while the uploader is offline.
Playback accepts only a clip whose confirmed content hash matches the comment.

GIF search uses CHK's existing GIPHY integration and the build-time `GIPHY_API_KEY`
setting, as in Orange. Set that variable in the environment before building with
Piston so it reaches the application build. Keep API keys out of committed source.

The save flow reuses the existing native image-sharing capability. iOS offers
Apple's [Save to Camera Roll activity](https://developer.apple.com/documentation/uikit/uiactivity/activitytype-swift.struct/savetocameraroll),
and the app declares `NSPhotoLibraryAddUsageDescription` for permission to add photos.

Party names are generated from `resources/party-words.txt`, an editable list of
animal and food words reused from CHK. Names look like “Squid Party” or “Potato Party”;
creating a party requires no name entry.

An app-local display adapter uses the supplied PNG artwork in Pelican's SVG-only branding
slots, including the desktop wordmark and QR icon, without changing shared crates.

The app supplies its `Invitation` payload to CHK's existing `Invitations<T>` wrapper.
CHK prepares a private mailbox derived from the invitation's random token, using
existing AIR inbox APIs. Copy, Share, and QR become available only after CHK reads
back the stored, authenticated party reference. A friend can then redeem the link
while the inviter's app is closed: CHK delivers the reference to the friend's normal
AIR account, and the party contract validates the token and adds that friend's own
signed identity. The inviter must still be a party member. Private party references
never use the public-profile mailbox.

Existing member parties prepare their invitations when the updated app starts;
the link format is unchanged. Pending joins remain on the Parties screen, and
completed requests are not replayed after leaving. Both people need the updated app.
The `hey-square://join/…` link needs the app installed; there is no hosted web landing page.

## Artwork

`resources/artwork/empty-party.png` shows the orange and pink wonky squares holding
an empty photo frame. `party-placeholder.png` uses the same pair high-fiving.
`profile-sunny.png` and `profile-cheeky.png` are the selectable orange and pink
profile characters. All use the app's dark background and warm brand palette.

The rounded icon is `resources/brand/app_icon.png`, packaged for macOS as
`macos/AppIcon.icns` using the app's Piston resource override. The opaque root
`icon.png` remains the iOS source, where the operating system supplies the corner mask.
The rounded PNG was edited with the built-in imagegen tool with transparent output.
Its final prompt was:

> Use case: precise-object-edit. Asset type: Hey, Square! native app icon. Edit target:
> the attached existing square PNG. Change ONLY the four corners of the outer black
> canvas: make the black tile a regular upright rounded square with a smooth corner
> radius of about 22% of its width. Outside those rounded corners must be genuinely
> transparent alpha. Preserve the existing orange, hot-pink and cream wonky nested-square
> artwork exactly: same shape, colors, subtle texture, rotation, position, and size.
> Preserve all existing black padding around the inner mark. The rounded black tile
> should touch the original canvas edges at their midpoints. Do not resize or redraw
> the inner mark. No border, shadow, glow, text, added objects, or extra outer margin.
> Keep the square canvas and output PNG with transparent clipped corners.

## Verification

Temporary tests covered Party serialization and edit authorization, profile
character selection with save/discard, the native-picker-to-album flow, four-column
geometry, placeholder-to-photo rendering, clone-safe background loading, and
uncropped photo viewing across portrait, landscape, square, and extreme ratios.
Additional checks covered leave authorization and photo preservation, legacy photo
serialization/hashes, new uploader/date roundtrips, and duplicate-upload metadata.
Delete authorization, preservation of other photos, and repeated-delete behavior also passed.
They passed and were removed per the workspace style guide.

The app, CHK, and Pelican pass Clippy for macOS and the iOS simulator target, and
Orange still compiles. Native macOS checks covered the centered empty-album artwork,
party editor, high-fiving Party icons, four-column tile sizes, and a mountain
placeholder resolving into its photo. Photo adding was verified in the rebuilt app
and confirmed by the user. The updated native build launches successfully.
The party-name header, Leave/Cancel navigation, Upload/Capture bumper buttons,
direct camera entry, and live macOS camera preview were also checked.
The latest build was checked for the QR page's single Share bumper, the photo info
data item and its uploader/date/actions, and navigation to the uploader's profile.
Public-profile checks cover nonowner edit rejection, one-time initialization,
blank username validation, and owner-offline first lookup using unmodified AIR.
The storage simulation verifies publication, targeted discovery, authenticated
relay into a fresh reader's catalog, and rejection of spoofed profile references,
including bogus references preceding the genuine one. Read-only lookup and
explicit publication use distinct signals, so looking someone up never publishes
the reader's own profile.
Native checks also verified the public profile editor, the same public username
in member and uploader data, and repeated watched-page navigation.
The CHK-only replacement was rebuilt with registry AIR 4.0.1 and checked for
successful launch, profile editing fields, and existing party albums.
Offline invitation tests use the real party contract with unmodified registry AIR
storage. They verify durable publication, a fresh reader joining after the inviter
disconnects, private-token isolation, authentication, delivery into the reader's
catalog, and rejection of changes before joining. A cold-replay test confirms a
completed invitation stays completed after leaving, even when recovery initially
sees only the request's initialization. Native checks verify invitation preparation
completes and the ready QR page offers a single Share button.

Comment tests cover exact existing-photo serialization and hashes, signed authorship,
thread isolation, retry deduplication, membership checks, text validation, and photo
deletion. A registry AIR storage test verifies a fresh member receives the comments
and a stale send after deletion produces a confirmed error without restoring the
thread. Text-composer tests cover blank/disabled submission, retained rejected drafts,
explicit clearing, text paste, excluded media controls, and unchanged Orange behavior.
Native macOS checks cover Photo → Comments → Photo info, the empty thread, and typing in the
composer without posting test comments to a real party. Media-comment tests cover
GIFs, stickers, photos, videos, existing text-action encoding, and signed metadata.
An offline video test verifies a later member retrieves the expected clip after
the uploader disconnects, skipping an unrelated clip in the mailbox.

Camera capture on an iPhone, saving to an iPhone's photo library, app-link
handoff, and multi-device AIR synchronization still need a device check. No
App Store upload or deployment has been performed.
