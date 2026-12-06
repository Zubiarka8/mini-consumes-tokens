import { useState } from 'react';
import { CounterLabel } from './CounterLabel';

export function Counter() {
  const [count, setCount] = useState(0);
  return <button onClick={() => setCount(count + 1)}><CounterLabel count={count} /></button>;
}
