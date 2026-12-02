export function Button({ label }: { label: string }) {
  return <button>{label}</button>;
}

function Icon() {
  return <i />;
}

export function Toolbar() {
  return (
    <nav>
      <Icon />
    </nav>
  );
}
