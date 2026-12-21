import Image from "next/image";
import type { ProductImage as Photo } from "../lib/catalog.ts";

export default function ProductImage({
  image,
  sizes,
  priority = false,
}: {
  image: Photo;
  sizes: string;
  priority?: boolean;
}) {
  return (
    <Image
      src={image.file}
      alt={image.alt}
      width={720}
      height={540}
      sizes={sizes}
      priority={priority}
      unoptimized={image.file.endsWith(".svg")}
      className="aspect-[4/3] h-auto w-full rounded-md bg-stone-100 object-cover"
    />
  );
}
