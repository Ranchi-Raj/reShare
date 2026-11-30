// Opens the browser’s write-permission picker for the requested destination.
export async function chooseSaveFolder(useReshareSubfolder) {
  const folder = await window.showDirectoryPicker({ id: "reshare-destination", mode: "readwrite" });
  if (!useReshareSubfolder || folder.name.toLowerCase() === "reshare") return folder;
  return folder.getDirectoryHandle("reShare", { create: true });
}

async function availableName(folder, name) {
  const dot = name.lastIndexOf(".");
  const stem = dot > 0 ? name.slice(0, dot) : name;
  const extension = dot > 0 ? name.slice(dot) : "";
  for (let index = 0; index < 1000; index++) {
    const candidate = index === 0 ? name : `${stem.slice(0, 120)} (${index})${extension}`;
    try {
      await folder.getFileHandle(candidate);
    } catch (error) {
      if (error.name === "NotFoundError") return candidate;
      if (error.name !== "TypeMismatchError") throw error;
    }
  }
  throw new Error("No unused file name is available in this folder.");
}

// Streams a received attachment to a new local file and waits for the save to finish.
export async function saveDownload(folder, name, url, signal) {
  const target = await availableName(folder, name);
  const response = await fetch(url, { cache: "no-store", signal });
  if (!response.ok || !response.body) throw new Error("Could not start the download.");
  try {
    const handle = await folder.getFileHandle(target, { create: true });
    const writable = await handle.createWritable();
    await response.body.pipeTo(writable, { signal });
  } catch (error) {
    if (!response.body.locked) await response.body.cancel().catch(() => {});
    throw error;
  }
  return target;
}
