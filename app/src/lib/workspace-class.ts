/**
 * What a workspace is used for (D278): personal or employer. Accounts, commit names, what may leave
 * this computer, and a setting's scope all follow the open workspace's class. The access policy may
 * name others; they read as their own word. No imports, so `npm test` runs it directly.
 */
export const CLASSES = ["personal", "employer"] as const;

export const classLabel = (cls: string): string => cls.charAt(0).toUpperCase() + cls.slice(1);

/** Where a setting applies, as a phrase: "in personal workspaces". */
export const inClass = (cls: string): string => `in ${cls} workspaces`;
