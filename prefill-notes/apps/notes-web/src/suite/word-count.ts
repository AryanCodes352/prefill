export function countWords(text: string): number {
  const trimmed = text.trim();
  return trimmed ? trimmed.split(/\s+/).filter(Boolean).length : 0;
}

export function formatWordCount(totalWords: number, selectedWords = 0): string {
  const unit = totalWords === 1 ? "word" : "words";
  if (selectedWords > 0) {
    return `${selectedWords} of ${totalWords} ${unit}`;
  }
  return `${totalWords} ${unit}`;
}
