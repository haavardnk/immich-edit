type Box = Pick<DOMRect, 'left' | 'top' | 'width' | 'height'>;

export function centreShift(before: Box, after: Box): { x: number; y: number } {
  return {
    x: after.left + after.width / 2 - (before.left + before.width / 2),
    y: after.top + after.height / 2 - (before.top + before.height / 2)
  };
}

export function layoutBox(element: HTMLElement): Box {
  let left = 0;
  let top = 0;
  for (let node: Element | null = element; node instanceof HTMLElement; node = node.offsetParent) {
    left += node.offsetLeft;
    top += node.offsetTop;
  }
  return { left, top, width: element.offsetWidth, height: element.offsetHeight };
}
