export function shuffled(tracks) {
  const result = [...tracks];
  for (let i = result.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [result[i], result[j]] = [result[j], result[i]];
  }
  return result;
}
// Preserve the exact playing occurrence even if it is itself a duplicate.
export function uniqueQueue(queue, index) {
  const seen = new Set(),
    songs = [];
  let current = 0;
  queue.forEach((song, i) => {
    if (i !== index && (song.id === queue[index]?.id || seen.has(song.id)))
      return;
    if (i === index) current = songs.length;
    seen.add(song.id);
    songs.push(song);
  });
  return { songs, index: current };
}
