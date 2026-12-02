export function UserList({ users }: { users: User[] }) {
  const visible = users.filter((u) => u.active);
  return (
    <ul className="users">
      {visible.map((u) => (
        <li key={u.id}>{u.name}</li>
      ))}
    </ul>
  );
}

export function OrderList({ orders }: { orders: Order[] }) {
  const visible = orders.filter((o) => o.open);
  return (
    <ul className="orders">
      {visible.map((o) => (
        <li key={o.ref}>{o.title}</li>
      ))}
    </ul>
  );
}

export function Empty({ message }: { message: string }) {
  return <p className="empty">{message}</p>;
}
