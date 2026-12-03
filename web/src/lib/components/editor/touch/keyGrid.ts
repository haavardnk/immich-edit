export type Digit = '0' | '1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9';

export type PadAction = {
  label: string;
  name?: string;
  icon?: string;
  small?: boolean;
  press: () => void;
};

export type PadHint = { hint: string };

export type PadKey = PadAction | PadHint;
