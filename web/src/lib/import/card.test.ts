import { cardFromInput } from '#lib/import/card.ts';
import { groupShots } from '#lib/import/shots.ts';
import { describe, expect, it } from 'vitest';

function file(name: string, folder = ''): File {
  const made = new File(['x'], name);
  Object.defineProperty(made, 'webkitRelativePath', { value: folder ? `${folder}/${name}` : '' });
  return made;
}

describe('cardFromInput', () => {
  it('keeps the folders of a card without its own name', () => {
    const card = cardFromInput([
      file('IMG_1.JPG', 'EOS/DCIM/100'),
      file('IMG_1.JPG', 'EOS/DCIM/101'),
      file('IMG_1.JPG', 'EOS/.Trashes')
    ]);
    expect(card?.name).toBe('EOS');
    expect(card?.files.map(({ path }) => path)).toEqual([
      'DCIM/100/IMG_1.JPG',
      'DCIM/101/IMG_1.JPG'
    ]);
  });

  it('keeps every loose file when two share a name', () => {
    const card = cardFromInput([file('IMG_1.JPG'), file('img_1.jpg'), file('IMG_2.JPG')]);
    expect(card?.name).toBe('3 files');
    const { shots } = groupShots(card?.files ?? [], new Set(['jpg']));
    expect(shots).toHaveLength(3);
  });

  it('answers nothing for an empty choice', () => {
    expect(cardFromInput([])).toBeNull();
  });
});
