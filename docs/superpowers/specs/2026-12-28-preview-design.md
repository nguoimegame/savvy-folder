# Preview and details (group 7: PREV-1 to 5)

- PDF, video, and audio stream directly from `http://sfe-file.localhost/<session>/<id>` (strictly these types, with Range support). Codecs unavailable in WebView2 cannot play.
- docx, xlsx, pptx: plain text only (no formatting). Legacy doc/xls/ppt formats are not supported yet.
- Title, tags, rating, and comments are edited via the Windows property system in a helper process; unsupported file types return an error.
- Details pane: Hide/Show button, Alt Shift P, drag the left edge to resize (persisted).
