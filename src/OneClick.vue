<script setup lang="ts">
import {getCurrent} from "@tauri-apps/plugin-deep-link";
import {fetch} from "@tauri-apps/plugin-http";
import {configKey} from "./ConfigUtils";
import {ComponentInstance, inject, ref, useTemplateRef} from "vue";
import {path} from "@tauri-apps/api";
import {download} from "@tauri-apps/plugin-upload";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {Stage} from "./synthriderz/types/stage.ts";
import {Playlist, PlaylistFile} from "./synthriderz/types/playlist.ts";
import {Avatar} from "./synthriderz/types/avatar.ts";
import {invoke} from "@tauri-apps/api/core";
import {debug, info, warn, error} from "@tauri-apps/plugin-log";
import Dialog from "./Dialog.vue";

const current = (await getCurrent())!.pop();

const url = new URL(current!);

const config = inject(configKey)!;

const baseSynthAPI = "https://synthriderz.com";

const assetName = ref("Undefined");
const assetAuthor = ref("");
const cover = ref<string | null>(null);
const downloadProgress = ref(0);
const duplicateDialog = useTemplateRef<ComponentInstance<typeof Dialog>>("duplicate-prompt");
const duplicateDialogRemeberSetting = ref(false);
const isPlaylist = ref(false);

let onExistOption : number = await config?.get("existing_mode") ?? 0;


enum DownloadTypes {
  Beatmap = "Beatmap",
  Stage = "Stage",
  Avatar = "Avatar",
  Playlist = "Playlist",
  Undefined = "Undefined"
}

let installingWhat: DownloadTypes = DownloadTypes.Undefined;
const targetFolder = new Map<DownloadTypes, string>([
  [DownloadTypes.Beatmap, "./SynthridersUC/CustomSongs"],
  [DownloadTypes.Stage, "./SynthridersUC/CustomStages"],
  [DownloadTypes.Avatar, "./SynthridersUC/Avatars"],
  [DownloadTypes.Playlist, "./SynthridersUC/CustomPlaylists"],
]);

const extractFilename = (contentDisposition: string) => {
  if (!contentDisposition) return null;

  // Split header into parts (e.g., ["attachment", "filename*=UTF-8''my%20file.pdf"])
  const parts = contentDisposition.split(';').map(part => part.trim());

  // Case 1: Handle filename* (UTF-8 encoded)
  const filenameStarPart = parts.find(part => part.startsWith('filename*='));
  if (filenameStarPart) {
    // Regex to extract charset and encoded filename (e.g., "UTF-8''my%20file.pdf")
    const match = filenameStarPart.match(/filename\*=([^']*)''(.*)/);
    if (match) {
      const encodedFilename = match[2];
      return decodeURIComponent(encodedFilename); // Decode URL-encoded characters
    }
  }

  // Case 2: Handle filename (basic or URL-encoded)
  const filenamePart = parts.find(part => part.startsWith('filename='));
  if (filenamePart) {
    // Remove "filename=" and trim quotes (e.g., "filename=report.pdf" → "report.pdf")
    const filename = filenamePart.replace(/^filename=/, '').replace(/["']/g, '');
    return decodeURIComponent(filename); // Decode URL-encoded characters
  }

  return null; // No filename found
};

debug(`Downloading for url ${url.toString()}`);
switch (url.host) {
  case "stage":
    installingWhat = DownloadTypes.Stage;
    break;
  case "avatar":
    installingWhat = DownloadTypes.Avatar;
    break;
  case "beatmap":
    installingWhat = DownloadTypes.Beatmap;
    assetName.value = "Beatmap";
    break;
  case "playlist":
    installingWhat = DownloadTypes.Playlist;
    break;
}

async function makeDownload(url: string, filepath: string, updateProgress: boolean = true) {
  info(`Starting download for ${url}`);
  try {
    await download(url, filepath, (pr) => {
      if(updateProgress) {
        downloadProgress.value = Math.round(Math.min((pr.progressTotal / pr.total) * 100, 100));
      }
    });
    info("Download completed.");
  } catch (err: any) {
    error("Failed to download!", {
      keyValues: {
        "error": err.toString()
      }
    });
  }
}


async function doDownload() {
  const synthFolder = await config.get<string>("synth_folder");
  if (typeof synthFolder === "string") {
    debug(`Synth Folder: ${synthFolder.toString()}`);
    if (targetFolder.has(installingWhat)) {
      const downloadFolder = await path.join(synthFolder, targetFolder.get(installingWhat)!);
      const params = url.pathname.split("/").filter(val => val);
      info(`Downloading to ${downloadFolder.toString()}`);

      switch (installingWhat) {
        case DownloadTypes.Stage: {
          info("Downloading stage");
          const id = params[0];
          let targetFile = params[1] ?? null;
          if (id) {
            const result = await fetch(`https://synthriderz.com/api/models/stages/${id}?join=files&join=files.file&fields=name&fields=cover_version`);
            const data = await result.json() as Stage;

            assetName.value = data.name;
            assetAuthor.value = data.user.username;
            cover.value = `https://synthriderz.com/api/models/stages/${id}/cover?v=${data.cover_version}`;

            let filename = null;
            if (!targetFile) {
              const target = data.latest_files.filter((file) => file.platform === "pc").at(-1)!;
              targetFile = target.file.id.toString();
              filename = target.file.filename;
            } else {
              const headData = await fetch(`https://synthriderz.com/api/models/stages/${id}/download?file_id=${targetFile}`, {method: "HEAD"});
              filename = extractFilename(headData.headers.get("content-disposition")!);
            }

            if (filename) {
              const savePath = await path.join(downloadFolder, filename);
              await makeDownload(`https://synthriderz.com/api/models/stages/${id}/download?file_id=${targetFile}`, savePath);
            }
          }
          break;
        }
        case DownloadTypes.Avatar: {
          info("Downloading avatar");
          const id = params[0];
          if (id) {
            const result = await fetch(`https://synthriderz.com/api/models/avatars/${id}`);
            const data = await result.json() as Avatar;
            const filename = data.filename_original;

            assetName.value = data.name;
            assetAuthor.value = data.user.username;
            cover.value = `https://synthriderz.com/api/models/avatars/${id}/cover?v=${data.cover_version}`;

            const savePath = await path.join(downloadFolder, filename);
            await makeDownload(`https://synthriderz.com/api/models/avatars/${id}/download`, savePath);
          }
          break;
        }
        case DownloadTypes.Beatmap: {
          info("Downloading beatmap");
          const id = params[0];
          let newSystem = false;
          let hash = id;
          if(params.length == 2) {
            debug("New Download Link with hash.");
            hash = params[1];
            newSystem = true;
          }
          if (id) {
            let filename = null;
            if(newSystem) {
              try {
                const beatmap = await fetch(`https://synthriderz.com/api/beatmaps/${id}`);
                const data = await beatmap.json();
                assetName.value = data["title"] + " by " + data["artist"];
                cover.value = `https://synthriderz.com/api/beatmaps/${id}/cover?v=${data["cover_version"]}`;
                filename = data["filename"];
              } catch (err: any) {
                error("An error occured while trying to obtain beatmap information.", {
                  keyValues: {
                    "error": err.toString()
                  }
                })
              }
            }

            if(filename === null) {
              try {
                info("Trying to obtain File Name from download link.");
                const headData = await fetch(`https://synthriderz.com/api/beatmaps/hash/download/${hash}`, {method: "HEAD"});
                filename = filename ?? extractFilename(headData.headers.get("content-disposition")!);
              } catch (err: any) {
                error("Failed to find fallback filename.", {
                  keyValues: {
                    "error": err.toString()
                  }
                })
              }
            }

            if (!filename) {
              error("Failed to obtain file name.");
              break;
            }

            info(`Downloading file ${filename}`);

            if(!newSystem) {
              assetName.value = filename;
            }

            debug("Combining save path.");
            const savePath = await path.join(downloadFolder, filename);
            debug("Checking if already exists.");
            let exists = await invoke("bmc_exists", {file: savePath, hash});
            debug(`Result: ${exists ? 'Yes': 'No'}`)
            let doContinue = null;

            if(exists) {
              info("Beatmap already downloaded.");
            }

            if(onExistOption) {
              doContinue = onExistOption === 2; // 2 means Redownload.
            }

            if (exists && doContinue === null) {
              info("Asking if we should dowload again.");
              const answer = await duplicateDialog.value?.open();
              doContinue = answer === "redownload";
            }

            if(doContinue || !exists) {
              try {
              await makeDownload(`https://synthriderz.com/api/beatmaps/hash/download/${hash}`, savePath);
              } catch (err: any) {
                error("An error occured while trying to download file.", {
                  keyValues: {
                    "error": err.toString()
                  }
                })
              }
            }
          }
          break;
        }
        case DownloadTypes.Playlist: {
          info("Downloading playinst");
          isPlaylist.value = true;

          const id = params[0];
          if (id) {
            const result = await fetch(`https://synthriderz.com/api/playlists/${id}`);
            const data = await result.json() as Playlist;

            assetName.value = data.name;
            assetAuthor.value = data.user.username;
            cover.value = `https://synthriderz.com/api/playlists/${id}/cover?v=${data.cover_version}`;

            let filename: string|null = data.filename_original;
            if(!filename) {
              const headData = await fetch(baseSynthAPI + data.download_url, {method: "HEAD"});
              filename = extractFilename(headData.headers.get("content-disposition")!);
            }

            if(!filename) {
              break;
            }

            const savePath = await path.join(downloadFolder, filename);
            await makeDownload(baseSynthAPI + data.download_url, savePath);

            const playlist = (await invoke("get_playlist", {playlistFile: savePath})) as PlaylistFile|null;
            if(playlist) {
              debug("Playlist data", {
                keyValues: {
                  "playlist": playlist.namePlaylist
                }
              });
              const total = playlist.dataString.length;
              for (const playlistIndex in playlist.dataString) {
                const playlistEntry = playlist.dataString[playlistIndex];
                const currentIdx = (parseInt(playlistIndex) + 1);
                downloadProgress.value = Math.floor(currentIdx / total * 100);
                assetName.value = playlistEntry.name + ` (${currentIdx} / ${total})`;
                assetAuthor.value = playlistEntry.beatmapper;

                const downloadUrl = baseSynthAPI + `/api/beatmaps/hash/download/${playlistEntry.hash}`;

                const headData = await fetch(downloadUrl, {method: "HEAD"});
                filename = extractFilename(headData.headers.get("content-disposition")!);

                if(!filename) {
                  break;
                }

                const savePath = await path.join(synthFolder, targetFolder.get(DownloadTypes.Beatmap)!, filename);
                console.log("Defining save path as", savePath);
                let exists = await invoke("bmc_exists", {file: savePath, hash: playlistEntry.hash});
                let doContinue = null;

                if(onExistOption) {
                  doContinue = onExistOption === 2; // 2 means Redownload.
                }

                if (exists && doContinue === null) {
                  const answer = await duplicateDialog.value?.open();
                  doContinue = answer === "redownload";
                  if(duplicateDialogRemeberSetting.value) {
                    onExistOption = doContinue ? 2 : 1;
                  }
                }

                if(doContinue || !exists) {
                  await makeDownload(downloadUrl, savePath, false);
                }
              }
            } else {
              warn("Failed to obtain playlist data.");
            }
          }
          break;
        }

        case DownloadTypes.Undefined:
          warn("This type is not yet supported.");
          break;
      }
    }
  }
}

doDownload().then(() => {
  setTimeout(() => {
    const window = getCurrentWindow();
    window.close();
  }, 2000);
})
</script>

<template>
  <img class="cover"
       :src="cover ?? ''"
       alt="" width="256" height="256">
  <main class="flex flex-col gap-4 justify-end items-center relative py-10">
    <div class="self-center grow place-content-center text-center">
      <p class="text-lg">Installing {{ installingWhat }}...</p>
      <p class="text-2xl font-bold">{{ assetName }}</p>
      <p v-if="assetAuthor">by {{ assetAuthor }}</p>
    </div>
    <div class="radial-progress text-primary" :style="{'--value': downloadProgress}" :aria-valuenow="downloadProgress"
         role="progressbar">{{ downloadProgress }}
    </div>

  </main>
  <Dialog :only-close="false" ref="duplicate-prompt">
    <h1 class="text-xl font-bold">Already downloaded</h1>
    <p>The beatmap {{assetName}} is already downloaded and identical.</p>
    <p>Do you want to redownload this map?</p>
    <template v-slot:actions>
      <div v-if="isPlaylist">
        <label class="label">Rember this setting
          <input type="checkbox" class="checkbox checkbox-neutral" v-model="duplicateDialogRemeberSetting">
        </label>
      </div>
      <button class="btn btn-primary" type="button" @click.prevent="() => { duplicateDialog?.closeWithData('redownload') }">Redownload</button>
      <button class="btn btn-neutral" type="button" @click.prevent="() => { console.log('skip'); duplicateDialog?.closeWithData('skip') }">Skip</button>
    </template>
  </Dialog>
</template>

<style scoped>
main {
  background: linear-gradient(to bottom, transparent 0%, var(--color-base-100) 90%);
  height: 100vh;
}

.cover {
  position: absolute;
  left: 0;
  top: 0;
  width: 100vw;
  height: 100vh;
  object-fit: cover;
  aspect-ratio: 1;
}
</style>