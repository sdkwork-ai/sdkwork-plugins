import type { PluginArtifactDriveDirectorySource } from './plugin-artifact-drive-directory-source';
import type { PluginArtifactDriveFileSource } from './plugin-artifact-drive-file-source';
import type { PluginArtifactGitSource } from './plugin-artifact-git-source';
import type { PluginArtifactUploadSource } from './plugin-artifact-upload-source';

/** Plugin artifact content source: a Drive archive, an existing Drive directory, a Git repository path, or an archive stored by the Plugins Backend API after an upload. */
export type PluginArtifactSource = PluginArtifactDriveFileSource | PluginArtifactDriveDirectorySource | PluginArtifactGitSource | PluginArtifactUploadSource;
