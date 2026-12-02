import React, { useState } from "react";

type ButtonProps = { label: string; onClick: () => void };

export function Button({ label, onClick }: ButtonProps) {
  return <button onClick={onClick}>{label}</button>;
}

export default function App() {
  const [count, setCount] = useState(0);
  return (
    <main>
      <Button label={`clicked ${count}`} onClick={() => setCount(count + 1)} />
    </main>
  );
}
