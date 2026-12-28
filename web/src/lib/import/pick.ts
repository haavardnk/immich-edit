import { canPickFolder, cardFromInput, pickFolder, type Card } from '#lib/import/card.ts';

function pickWith(set: (input: HTMLInputElement) => void): Promise<Card | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    set(input);
    input.addEventListener('change', () => resolve(cardFromInput(input.files ?? [])));
    input.addEventListener('cancel', () => resolve(null));
    input.click();
  });
}

export function chooseFolder(): Promise<Card | null> {
  return canPickFolder() ? pickFolder() : pickWith((input) => (input.webkitdirectory = true));
}

export function chooseFiles(): Promise<Card | null> {
  return pickWith(() => undefined);
}
