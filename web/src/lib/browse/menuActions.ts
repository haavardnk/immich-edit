export interface MenuActionInfo {
  label: string;
  icon: string;
  danger: boolean;
  note?: string;
}

export type MenuGroups<A extends string> = readonly (readonly A[])[];
