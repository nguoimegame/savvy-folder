# Content search, entire PC, properties, history (group 6: FIND-1 to 4)

- In the search box, buttons "Search file contents" and "Search entire PC" use Windows Search (`ISearchFolderItemFactory`, File Explorer AQS syntax) in a helper process, capped at 500 results and 45 seconds.
- Plain text searches both names and contents; `author:`, `tags:`, `datetaken:`… are passed through as is.
- Double-clicking a result opens its containing folder and selects it.
- Recent and saved queries are stored in `localStorage` (`sfe.searches`).
- Limitations: locations not indexed by Windows are slow to search; searching the entire PC relies on the index and may time out.
