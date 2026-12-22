// The project limits, which the page, the MCP server and the module share.
// The module reads this file when it is built and takes each value as one
// decimal integer.

// The source a compile takes, all files together.
export const MAX_PROJECT_BYTES = 4194304;
// The source of a project the page saves, or a link carries. The saved
// projects share the browser's quota, about 5 MiB, and each save writes all
// of them.
export const MAX_SAVED_BYTES = 262144;
export const MAX_PROJECT_FILES = 32;
