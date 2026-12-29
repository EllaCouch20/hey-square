# Hey, Square!

## Current CHK / pelican-chk migration

The app follows Orange's current `pelican_chk::run!` setup. CHK activities provide
the header actions along with their content. The Pelican bridge loads the dark
pink theme, the app's own SVG icons, and the PNG wordmark for desktop navigation.

Keep interface icons in `resources/icons/` under the names Pelican uses, including
icons on confirmation badges and attachment previews. Match the rounded white
strokes and inset `-2 -2 28 28` viewBox so Pelican can tint them consistently.

This local build starts fresh with `Party.v3` and `JoinRequest.v3`. It leaves
the previous records untouched. Version 2 parties, photos, comments and
invitations are unavailable in this build. Public profiles still use CHK.

All UI methods live on `HeySquare` in [lib.rs](src/lib.rs). [air.rs](src/air.rs)
contains the `Party` and `JoinRequest` contracts and their synchronization services.
Squares are CHK contacts backed by `Profile` and `PublicProfile`.
[main.rs](src/main.rs) is the native entry point.

### Preserved functionality

- The Parties tab shows each party's name and photo count. New parties start
  with a generated animal or food name.
- **Squares** automatically adds people you share a party with to your CHK
  contacts. Use **New Square** to paste or scan an AirName without sharing
  a party. Each person appears once and stays in Squares after a party ends.
- Below the member list, **Add Member** gives a selected contact access to
  the party and its photos. You can also enter, paste or scan their AirName.
  **Show QR Code** opens the party invitation once it is ready. Its **Share**
  button opens the system share sheet. AIR `ContractDelivery` lets friends join
  while the inviter is offline.
- Edit the party picture and name directly on the party info page. Tap a member
  to view their profile. Mute or unmute a party and leave it from the actions
  below its picture. Each action asks for confirmation. AIR remembers the
  notification setting on this device and turns it off when you leave.
- Albums scroll vertically with one photo per row, newest first. Tap a photo
  to open it full screen, then tap the message bubble for Comments. Open
  Photo Info from the channel header. Empty albums show a short prompt above
  the Upload and Capture buttons.
- Photo upload/capture, whole-image viewing, uploader/date information,
  sharing through the system sheet, and uploader-only deletion.
- Each photo has its own CHK channel and inline composer for messages,
  GIFs, stickers and media.
- Party member lists and Photo Info show your name with `(You)`.
  Comment headers use the standard CHK channel username.
  The profile picker shows each username and shortened AirName. The active profile has a `Current` label.
  Message Info lists you as `You`. **View Profile** on your own photo opens **My Profile**.
- Upload opens the photo library directly. Choosing a photo adds it to the
  album and canceling leaves the album unchanged.
- When party membership changes, members share the public profiles they
  already have with new members. This works even when a profile owner is offline.
- The [screenshot helper](scripts/app-store-screenshots/README.txt) uses
  current CHK activities, fictional accounts, and four stock photos.
- My Profile has Orange's Copy, Display QR Code, Share, and Link to Device
  actions. Copy, QR and Share use the AirName. The Profiles button lets you
  create, link or switch profiles. New public profiles receive one of the ten
  characters at random.

### Functionality simplified or unavailable

| Previous behavior | Current behavior and missing API |
| --- | --- |
| Direct camera capture | Capture opens an attachment page. Choose Take Photo, press Send, then go Back. The bridge does not expose the camera result directly to the album action. |
| Global public profile lookup by AirName | Party members can forward public profiles. If nobody online has a profile yet, its AirName is shown until the profile is shared. |
| App-specific photo encoding | CHK's current media pipeline limits photos to 1,600 pixels on the longest edge and encodes them as JPEG. Saving/sharing uses that stored copy. |

The original app icon remains in the native packaging resources and QR branding.
Mobile navigation uses the standard tab layout and page titles.

For local builds, run Cargo from the Hey, Square directory. The ignored
`.cargo/config.toml` supplies Pelican's build-time `GIPHY_API_KEY` there.

### Photo channels

Each upload creates a group `ChatRoom` and stores its AIR instance ID on
`PartyPhoto`. Comments use `Activity::view_and_input`, `Display::messages`
with `MessageType::Channel`, and `ChatRoom::send_message`. Party membership
and mute changes apply to the photo channels. A new member may receive the
album before an existing member shares the channels.

### Build

Run these from the Hey, Square directory to build the Mac app and iOS library
and check both targets. The iOS library build does not sign or upload an archive.

```sh
cargo build --offline --locked --target-dir ../target
cargo build --offline --locked --lib --target aarch64-apple-ios --target-dir ../target
cargo clippy --offline --locked --all-targets --target-dir ../target
cargo clippy --offline --locked --all-targets --target aarch64-apple-ios --target-dir ../target
```

## Earlier implementation notes

The notes below describe the pre-migration implementation and asset provenance.
For the current app's behavior and limitations, use the migration section above.

**Be there or be square.**

A minimal native photo-sharing app using CHK and AIR, based on Orange's setup.

- A public profile with a username, photo, and About me, including ten wonky-square
  characters to choose from. New profiles start with one randomly assigned character;
  existing profiles keep their current photo.
- A **Squares** tab lists people in your current parties once each. Tap a person
  to view their public profile, including their AirName with a Copy action;
  the list updates as party membership changes.
- Create a **Party** with an automatically generated animal or food name.
- Show its QR code with one Share button, or share/copy the link from Party info.
- Join by scanning a QR code, pasting a link, or opening an app link.
- Open a Party's info page to see its photo, members, and invite options, with the
  Party name in the header. Tap a member to open their Square profile.
  The Party's edit icon opens the name/photo editor.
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
  on Mac. The uploader's separate profile page shows their username, photo, About me,
  and AirName.
- Each photo has a Comments page with room-style messages showing public avatars,
  usernames, and timestamps; your own username includes **(You)**. Its message bar supports
  text, emoji, GIFs, stickers, photo and video uploads, and camera captures. Attachments stay
  in the composer until Send is tapped; photos and videos can be opened from the thread.

The supplied wordmark has extra space between the logo and lettering, and the app
icon has more black space around the square and rounded outer corners. The app uses a dark theme with the
pink from the logo (`#FC2664`) as its brand color. It starts empty.
Interface icons use a custom set of wonky SVG drawings: a party popper for Parties,
a pair of square characters for Squares, and rounded, slightly uneven controls throughout
the app. The drawings are inset within their icon boxes for extra breathing room.
Stickers use a round, peeled-corner icon to distinguish them from Square profiles.
Blank profile photos use the single smiling square; the Squares tab uses two together.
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

GIF search uses CHK's existing GIPHY integration and the required build-time `GIPHY_API_KEY`
setting, as in Orange. The ignored `.cargo/config.toml` supplies it for local builds;
other build environments must provide it before running Piston. A missing key stops
the build instead of silently disabling the picker. Keep API keys out of committed source.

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

Existing member parties prepare their invitations when the updated app starts.
Creating or joining opens the Party view directly. A first-time join shows the Party
artwork while AIR retrieves its data, then displays the album in place as soon as local
membership is available. The Parties list contains parties, without join-status rows.
Join tracking stays in the background; Leave becomes available after durable completion
so a restart cannot replay a join after leaving. Both people need the updated app.
Invitations use `https://therampstack.com/hey-square/join/#…`. The private invitation
payload and an encoded party-name snapshot stay in the fragment, which browsers do
not send to the website. The landing page names the party and says “Be there or be square.”
Its display name does not affect which authenticated party the app joins. The landing
page offers Open app using `hey-square://join/…`, or Copy invitation for pasting into
Join. It also links to `https://apps.apple.com/app/id6837790158`. After installing,
friends return to the invitation and tap Open app; downloading the app alone does
not redeem the invitation. The app validates both the website URL and this app-opening transport.
macOS currently requires pasting the link because its runtime does not deliver app links.
The iOS app declares `applinks:therampstack.com` in `ios/HeySquare.entitlements`.
Automatic opening requires a signed build provisioned for Associated Domains and the
website's Apple association file to include `RYYG6X8WK7.org.ramp.hey-square`.

## Artwork

`resources/artwork/empty-party.png` shows the orange and pink wonky squares holding
an empty photo frame. `party-placeholder.png` uses the same pair high-fiving.
The ten selectable profile characters are Sunny, Cheeky, Bashful, Sleepy, Groovy,
Goofy, Dreamy, Spicy, Curious, and Giggly, stored as `profile-{name}.png` with lowercase
names. All use the app's dark background and warm brand palette.

The eight additional avatars were generated with the built-in `image_gen` tool,
one call per avatar, using `transparent_background: false`. Each call passed
`resources/artwork/profiles/sunny.png` first and `resources/artwork/profiles/cheeky.png`
second as `referenced_image_paths`, resolved to absolute paths in this checkout.
The selected PNGs were copied unchanged into `resources/artwork/`; the exact prompts
are recorded below. Sunny and Cheeky were preserved as the original style references.

<details>
<summary>Bashful, Sleepy, and Dreamy — exact generation prompts</summary>

For each character, concatenate this common prefix, one newline, and its character paragraph.

```text
Use case: stylized-concept.
Asset type: one square PNG profile avatar for the Hey, Square! app.
Input images: Image 1 (Sunny) and Image 2 (Cheeky) are STYLE REFERENCES ONLY. Create one new character belonging to their exact graphic family; do not copy either existing expression.
Scene/backdrop: uniform pure black #000000 opaque square canvas.
Style/medium: flat chunky printed illustration; one gently tilted, wonky rounded-square head with asymmetrical rounded corners, subtly bowed edges, and soft fine print grain. Match the original references' big simple facial features and confident, clean silhouettes. Flat color, no volumetric modeling.
Composition/framing: centered head only, all of its edges visible, occupying about 75% of the square canvas in both directions, with generous approximately 12% black margin on every side. Eyes and mouth must stay clear at small avatar sizes.
Color palette: warm orange #FF9E12, hot pink #FC2664, warm cream #F5EDDA, near black facial features; keep this palette and subtle cream variations only.
Constraints: one character only, head only. No ears, hair, horns, animal features, limbs, body, objects, text, letters, borders, watermarks, 3D, glossy shine, cast shadows, background texture, gradients or scenic elements. Do not make a sprite sheet. Output a single square avatar.
```

**Bashful** (`profile-bashful.png`)

```text
Character: Bashful. A warm cream wonky square head. Two slightly smaller cream/off-white eyes than Sunny's, with large black pupils both looking bashfully sideways. Clearly readable eyes against the cream face through subtle warm cream contrast, without heavy eye outlines. Two small hot-pink wonky square blush cheeks. A tiny, shy, curved black closed-mouth smile. Sweet reserved personality. Keep the same organic square geometry, flat printed style, and black framing as the references.
```

**Sleepy** (`profile-sleepy.png`)

```text
Character: Sleepy. A pale warm-orange wonky square head. Two heavy half-closed warm-cream eyes with soft bold black eyelids and partially visible black pupils, clearly peacefully sleepy rather than sad. A tiny relaxed curved black sleepy smile and small hot-pink square cheeks. Keep the same organic square geometry, flat printed style, and black framing as the references.
```

**Dreamy** (`profile-dreamy.png`)

```text
Character: Dreamy. A warm cream wonky square head. Two oversized simple black eyes, each containing one simple warm-cream four-point star highlight. A small soft happy curved black smile, hot-pink square blush cheeks, and very faint warm-orange accents confined to the face. Wonderstruck daydreaming personality. Keep the same organic square geometry, flat printed style, and black framing as the references.
```

</details>

<details>
<summary>Groovy, Goofy, and Curious — exact generation prompts</summary>

For each character, concatenate the common prefix, one newline, its subject, one newline, and the common ending.

Common prefix:

```text
Use case: illustration-story.
Asset type: one square PNG profile avatar for the Hey, Square! photo-sharing app.
Input images: Image 1 (profile-sunny.png) and Image 2 (profile-cheeky.png) are style and composition references only. Make a distinct new personality in exactly the same visual family; do not modify the reference files.
Scene/backdrop: completely flat pure black square canvas.
Style/medium: match the references' flat 2D chunky cut-paper illustration, softly irregular rounded-square silhouette, gently leaning face, and subtle fine print-grain texture. Large simple cream and black facial shapes with minimal detail. No outline around the head.
Composition/framing: exactly one centered head-only wonky square, its complete silhouette occupying about 75% of the canvas width and height. Maintain generous even black margins of about 12% on all four sides, with no cropping. Match the original avatars' scale and framing.
Color palette: orange #FF9E12, hot pink #FC2664, cream #F5EDDA, black #000000.
```

**Groovy** (`profile-groovy.png`)

```text
Subject/personality: Groovy — a hot-pink wonky square face wearing chunky black sunglasses with one simple cream glint. A relaxed asymmetric friendly grin and two small orange cheeks. The sunglasses are bold flat shapes, not realistic eyewear. Cheerful, laid-back personality.
```

**Goofy** (`profile-goofy.png`)

```text
Subject/personality: Goofy — an orange wonky square face with uneven large cream googly eyes, one slightly larger than the other, and off-center black pupils. A lopsided friendly black grin with a little hot-pink tongue. Cute silly energy, never frightening or grotesque.
```

**Curious** (`profile-curious.png`)

```text
Subject/personality: Curious — a golden-orange wonky square face with one raised curved black eyebrow. Big cream eyes with black pupils looking upward to one side, a small curious black O-shaped mouth, and small hot-pink cheeks. Wondering, inquisitive and friendly.
```

Common ending:

```text
Constraints: a single avatar, not a sprite sheet or collage. No ears, hair, animal features, limbs, body, scenery, text, lettering, caption, border, watermark, 3D effects, glossy materials, gradients, cast shadows, or extra objects. Preserve the reference family style closely. Square opaque PNG, black background.
```

</details>

<details>
<summary>Spicy and Giggly — exact generation prompts</summary>

Substitute `{NAME}`, `{SUBJECT}`, and `{PALETTE}` verbatim from the values below; all other text is shared.

```text
Use case: illustration-story
Asset type: Hey, Square! selectable profile character PNG, one square image.
Primary request: Create {NAME}, a new character matching the two provided Sunny and Cheeky style references. These images are style references only; generate one new character, never a sheet or collage.
Subject: {SUBJECT}
Style/medium: Flat 2D chunky cut-paper illustration, soft subtle print grain, exactly the same simple graphic family as the references.
Composition/framing: Square canvas, pure black opaque background. Center the entire head, occupying about 75 percent of both canvas width and height, with about 12 percent black breathing room on every side. Keep all features inside the square head, readable at a tiny profile-avatar size.
Color palette: {PALETTE}
Constraints: No animal ears, hair, body, limbs, accessories, text, border, watermark, 3D depth, lighting effects, gradients, or shadows. Only one friendly wonky square face on black. Preserve reference simplicity, texture, shape language, and proportions.
```

**Spicy** (`profile-spicy.png`)

```text
NAME: Spicy
SUBJECT: One saturated orange-red/coral wonky square head with asymmetrical rounded corners. Two cream eyes with black pupils, one raised chunky black eyebrow and one lowered eyebrow, a playful confident side-grin, and small orange cheeks. Mischievous and friendly, not angry.
PALETTE: Orange-red/coral, brand orange, hot pink, warm cream, black only.
```

**Giggly** (`profile-giggly.png`)

```text
NAME: Giggly
SUBJECT: One hot-pink wonky square head with asymmetrical rounded corners. Two joyful squeezed-shut curved black eyes, a big open laughing black mouth with a single cream tooth, and little orange cheeks. Both eyes are squeezed shut with laughter: no wink or open eye. Cheerful and clearly distinct from Cheeky's wink.
PALETTE: Hot pink, brand orange, warm cream, black only.
```

</details>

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

Latest host and iOS-simulator Clippy checks and native macOS rendering of all ten profile
choices passed, with the existing photo unchanged; no fresh-profile live test was performed.

Camera capture on an iPhone, saving to an iPhone's photo library, app-link
handoff, and multi-device AIR synchronization still need a device check. No
App Store upload or deployment has been performed.
