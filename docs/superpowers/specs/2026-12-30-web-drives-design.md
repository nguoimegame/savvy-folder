# Cloud storage pages inside the app

The user asked for the two websites to be embedded in SavvyFolder "like an iframe".

| Code | Implementation |
|---|---|
| SYS-24 | A **Web** group in the sidebar with Google Drive and OneDrive. Each opens the real website in the main pane, as a virtual page (`sfe:web:google`, `sfe:web:onedrive`) with tabs and history like Home |
| SYS-25 | Dropbox, MEGA and TeraBox in the same group (`sfe:web:dropbox`, `sfe:web:mega`, `sfe:web:terabox`), with the same behavior and isolation |

## Approaches

| Approach | Outcome |
|---|---|
| `<iframe>` in the React page | Impossible. Google sends `X-Frame-Options: DENY` on sign-in and `SAMEORIGIN` on Drive. The app's own webview is also cut off from the network on purpose |
| Tauri child webview (`unstable`) | Rejected. A second webview in `main` makes every command taking `WebviewWindow` fail, and the feature is unstable |
| **Borderless child window (`WS_CHILD`) with its own webview** | Chosen. Clipped to and moves with the main window, so it looks like an iframe |

## Behavior

- The page keeps running, uploads included, while any tab shows it or can return to it with Back or Forward. It closes with the last such tab.
- Returning to the app without a click (`Alt Tab`) gives focus back to the page if it had it.
- Updating closes the app, so with a page open it asks first, naming the open pages.
- A native window always covers HTML, so the page hides while a menu, dialog or suggestion list overlaps it.
- The page fills the main pane edge to edge, with the same rounded corners. No bar of its own: the app's Refresh and F5 reload it, and `Alt ←` goes back while the page has focus. The host name is therefore not shown (the user asked to drop the bar).
- Links that open a new window get a window of the app sharing the same sign-in, with the real host in its title. It outlives the main window, so an open document is not lost.
- Word, Excel, PowerPoint and mail links go to those programs; WebView2 asks first.

## Isolation

- Separate WebView2 profile in `%LOCALAPPDATA%\app.savvyfolder\web`. The main webview keeps its network block; CSP, `additionalBrowserArgs` and `capabilities/main.json` are unchanged.
- App commands are refused unless the caller is the `main` webview. So are `sfe-file` and `sfe-ext`, which would otherwise let a website read open files.
- Only `https` and `http` pages can be navigated to, never `localhost` over `http`; `file:` and other program links are refused, except the Office and mail ones above.
- SmartScreen stays on, unlike in the main webview, which has no network.
- Uninstalling removes the profile, and with it the sign-ins.
- Nothing is contacted until the user opens one of the pages.

## Non-goals

- More sites for now (Box, iCloud Drive, Proton Drive, pCloud, Yandex Disk): each takes a row in the sidebar for everyone. Add them once there is a way to choose which ones show.
- Handing files to a site's own desktop program (`mega://` and the like): only Office and mail links leave the app.
- Listing cloud files in the app's own table, or signing in through an API: needs registered OAuth apps and stored tokens.
- App shortcuts while the web page has focus: keys belong to the page.
- An allowlist of hosts: company accounts sign in through their own domains.
