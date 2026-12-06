import Link from 'next/link';

export default function ProductNotFound() {
  return (
    <p>
      No such product. <Link href="/">Back to the shop</Link>
    </p>
  );
}
