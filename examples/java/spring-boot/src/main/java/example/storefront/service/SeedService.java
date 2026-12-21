package example.storefront.service;

import example.storefront.domain.*;
import example.storefront.repository.*;
import example.storefront.support.StoreException;
import java.security.SecureRandom;
import java.time.LocalDateTime;
import java.util.List;
import java.util.Map;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** Deterministic fictional data. Safe to run repeatedly; it also resets the demo passwords. */
@Service
@RequiredArgsConstructor
public class SeedService {
    public record Item(String name, long price, int stock, boolean membersOnly) {}

    public static final LocalDateTime EPOCH = LocalDateTime.of(2026, 1, 1, 0, 0);
    public static final LocalDateTime FAR_FUTURE = LocalDateTime.of(2030, 1, 1, 0, 0);
    public static final Map<String, List<Item>> CATALOG = new java.util.TreeMap<>(Map.of(
            "Stationery", List.of(new Item("Dot Grid Notebook", 550, 40, false), new Item("Fountain Pen", 2800, 12, false),
                    new Item("Brass Pencil Case", 1990, 0, false), new Item("Archival Ink Set", 3400, 6, true)),
            "Kitchen", List.of(new Item("Enamel Mug", 1200, 30, false), new Item("Pour-over Kettle", 4850, 8, false),
                    new Item("Walnut Cutting Board", 3900, 5, false), new Item("Copper Saucepan", 12900, 3, true)),
            "Outdoors", List.of(new Item("Trail Water Bottle", 1600, 25, false), new Item("Wool Beanie", 2200, 18, false),
                    new Item("Compact Tent", 18900, 2, false), new Item("Field Binoculars", 9500, 4, false))));
    // Alt text per bundled photo in gallery order; credits are in static/img/photos/CREDITS.md.
    public static final Map<String, List<String>> PHOTOS = Map.ofEntries(
            Map.entry("dot-grid-notebook", List.of("Close-up of a spiral notebook binding", "Hand writing in an open notebook")),
            Map.entry("fountain-pen", List.of("Close-up of a two-tone fountain pen nib", "Fountain pen writing on paper")),
            Map.entry("brass-pencil-case", List.of("Assorted school pencil cases", "Pencil case filled with pencils")),
            Map.entry("archival-ink-set", List.of("Old glass inkwell", "Decorative metal inkwell")),
            Map.entry("enamel-mug", List.of("White enamel mug", "Enamel mug on a table")),
            Map.entry("pour-over-kettle", List.of("Cast iron tea kettle", "Pour-over coffee setup with a kettle")),
            Map.entry("walnut-cutting-board", List.of("Wooden cutting board", "Chopping onions on a wooden cutting board")),
            Map.entry("trail-water-bottle", List.of("Several reusable water bottles")),
            Map.entry("wool-beanie", List.of("Knit cap with a matching loop scarf", "Knit cap with a neck warmer")),
            Map.entry("compact-tent", List.of("Dome tent at a lakeside campsite", "Tent pitched beside a mountain trail")),
            Map.entry("field-binoculars", List.of("Pair of binoculars", "Compact 8x30 binoculars")));

    private final CategoryRepository categories;
    private final ProductRepository products;
    private final InventoryService inventory;
    private final MembershipPlanRepository plans;
    private final CouponRepository coupons;
    private final ReturnPolicyRepository policies;
    private final UserRepository users;
    private final AccountService accounts;
    private final CartService cart;
    private final CheckoutService checkout;
    private final ShippingService shipping;
    private final StoreOrderRepository orders;
    private final org.springframework.security.crypto.password.PasswordEncoder encoder;

    /** Seeds with the given password, or a generated all-digit one; returns the password in use. */
    @Transactional
    public String seed(String password) {
        String effective = password == null || password.isBlank() ? generatePassword() : password;
        if (!effective.matches("[0-9]{8,64}")) {
            throw new StoreException("Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.", "password");
        }
        CATALOG.forEach((categoryName, items) -> {
            Category category = categories.findBySlug(slug(categoryName)).orElseGet(Category::new);
            category.setName(categoryName);
            category.setSlug(slug(categoryName));
            categories.save(category);
            items.forEach(item -> seedProduct(category, categoryName, item));
        });
        seedPromotions();
        seedUser("maria.manager@storefront.example", "Maria", Role.MANAGER, null, effective);
        seedUser("sam.support@storefront.example", "Sam", Role.SUPPORT, null, effective);
        seedUser("alice@storefront.example", "Alice", Role.CUSTOMER, null, effective);
        seedUser("bruno@storefront.example", "Bruno", Role.CUSTOMER, "plus", effective);
        seedSampleOrder();
        return effective;
    }

    static String slug(String name) {
        return name.toLowerCase().replaceAll("[^a-z0-9]+", "-").replaceAll("^-|-$", "");
    }

    private static String generatePassword() {
        SecureRandom random = new SecureRandom();
        StringBuilder digits = new StringBuilder();
        for (int i = 0; i < 12; i++) {
            digits.append(random.nextInt(10));
        }
        return digits.toString();
    }

    private void seedProduct(Category category, String categoryName, Item item) {
        String slug = slug(item.name());
        boolean created = products.findBySlug(slug).isEmpty();
        Product product = products.findBySlug(slug).orElseGet(Product::new);
        product.setCategory(category);
        product.setName(item.name());
        product.setSlug(slug);
        product.setPriceCents(item.price());
        product.setMembersOnly(item.membersOnly());
        product.setDescription(item.name() + ", part of our " + categoryName.toLowerCase() + " range.");
        product.setShortDescription(item.name() + " from the " + categoryName.toLowerCase() + " range.");
        product.getImages().clear();
        List<String> alts = PHOTOS.getOrDefault(slug, List.of());
        for (int i = 0; i < alts.size(); i++) {
            ProductImage image = new ProductImage();
            image.setProduct(product);
            image.setPosition(i);
            image.setPath("/img/photos/" + slug + "-" + (i + 1) + ".jpg");
            image.setAltText(alts.get(i));
            product.getImages().add(image);
        }
        products.save(product);
        if (created && item.stock() > 0) {
            inventory.adjust(product, item.stock(), "restock", "seed");
        }
    }

    private void seedPromotions() {
        plan("basic", "Basic", 399, 5, false);
        plan("plus", "Plus", 799, 10, true);
        // `value` is a percent for percent coupons and whole currency units for fixed ones.
        coupon("WELCOME10", CouponKind.PERCENT, 10, 0, false, FAR_FUTURE, null);
        coupon("PLUS15", CouponKind.PERCENT, 15, 0, true, FAR_FUTURE, null);
        coupon("BIG20", CouponKind.FIXED, 20, 10000, false, FAR_FUTURE, 500);
        coupon("EXPIRED5", CouponKind.FIXED, 5, 0, false, LocalDateTime.of(2026, 1, 31, 0, 0), null);
        policy(1, 14, 0, false, "Unused items can be returned within 14 days of delivery.");
        policy(2, 30, 10, true, "Return within 30 days of delivery; a 10% restocking fee applies.");
    }

    private void plan(String code, String name, long fee, int percent, boolean freeShipping) {
        MembershipPlan plan = plans.findByCode(code).orElseGet(MembershipPlan::new);
        plan.setCode(code);
        plan.setName(name);
        plan.setMonthlyFeeCents(fee);
        plan.setDiscountPercent(percent);
        plan.setFreeShipping(freeShipping);
        plans.save(plan);
    }

    private void coupon(String code, CouponKind kind, int value, long minimum, boolean membersOnly, LocalDateTime until, Integer limit) {
        Coupon coupon = coupons.findByCodeIgnoreCase(code).orElseGet(Coupon::new);
        coupon.setCode(code);
        coupon.setKind(kind);
        coupon.setValue(value);
        coupon.setMinSubtotalCents(minimum);
        coupon.setMembersOnly(membersOnly);
        coupon.setValidFrom(EPOCH);
        coupon.setValidUntil(until);
        coupon.setMaxRedemptions(limit);
        coupons.save(coupon);
    }

    private void policy(int version, int days, int fee, boolean active, String summary) {
        ReturnPolicy policy = policies.findByVersion(version).orElseGet(ReturnPolicy::new);
        policy.setVersion(version);
        policy.setWindowDays(days);
        policy.setRestockingFeePercent(fee);
        policy.setActive(active);
        policy.setSummary(summary);
        policies.save(policy);
    }

    private void seedUser(String email, String name, Role role, String planCode, String password) {
        User user = users.findByEmailIgnoreCase(email).orElseGet(() -> accounts.register(name, email, password, role));
        user.setRole(role);
        user.setPasswordHash(encoder.encode(password));
        user.setPlan(planCode == null ? null : plans.findByCode(planCode).orElseThrow());
        users.save(user);
        if (accounts.addresses(user).isEmpty()) {
            accounts.addAddress(user, "12 Harbour Street", "Portville", "40100");
        }
    }

    /** One delivered order for alice, so returns can be tried straight away. */
    private void seedSampleOrder() {
        User alice = users.findByEmailIgnoreCase("alice@storefront.example").orElseThrow();
        if (!orders.findByUserOrderByIdDesc(alice).isEmpty()) {
            return;
        }
        cart.add(alice, products.findBySlug("enamel-mug").orElseThrow().getId(), 2);
        cart.add(alice, products.findBySlug("dot-grid-notebook").orElseThrow().getId(), 1);
        Address address = accounts.addresses(alice).get(0);
        StoreOrder order = checkout.placeOrder(alice, address.getId(), "4242 4242 4242 4242", "seed-sample-order", null);
        for (int i = 0; i < 3; i++) {
            shipping.advance(order);
        }
    }
}
