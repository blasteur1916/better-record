
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";
import { t } from "../i18n";

type Props = {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
  label: string;
};

export function SearchField({ value, onChange, placeholder, label }: Props) {
  return (
    <div className="flex h-11 min-w-0 flex-1 items-center gap-3 rounded-lg bg-panel px-4 transition-colors duration-200 focus-within:bg-raised">
      <Icon name="search" size={19} className="shrink-0 text-fg-subtle" />
      <input
        type="search"
        aria-label={label}
        value={value}
        placeholder={placeholder}
        onChange={(e) => {
          onChange(e.target.value);
        }}
        className="min-w-0 flex-1 bg-transparent text-sm text-fg outline-none placeholder:text-fg-subtle [&::-webkit-search-cancel-button]:hidden"
      />
      {value !== "" && (
        <IconButton
          icon="close"
          label={t("Clear search")}
          size="sm"
          className="-mr-1.5"
          onClick={() => {
            onChange("");
          }}
        />
      )}
    </div>
  );
}
