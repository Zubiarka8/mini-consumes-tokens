package example.storefront;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.springframework.security.test.web.servlet.request.SecurityMockMvcRequestPostProcessors.csrf;
import static org.springframework.security.test.web.servlet.request.SecurityMockMvcRequestPostProcessors.user;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.content;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.redirectedUrl;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

import example.storefront.domain.*;
import example.storefront.repository.*;
import example.storefront.service.*;
import example.storefront.support.StoreException;
import example.storefront.web.Redirects;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.*;
import java.util.function.Supplier;
import org.flywaydb.core.Flyway;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.boot.webmvc.test.autoconfigure.AutoConfigureMockMvc;
import org.springframework.mock.web.MockHttpServletRequest;
import org.springframework.mock.web.MockHttpSession;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.support.TransactionTemplate;
import org.springframework.test.web.servlet.MockMvc;

/** End-to-end checks on an in-memory database that is rebuilt and re-seeded before every test. */
@SpringBootTest(properties = {"spring.datasource.url=jdbc:h2:mem:storefront-test;DB_CLOSE_DELAY=-1", "spring.flyway.clean-disabled=false", "store.mail.dir=target/test-mail"})
@AutoConfigureMockMvc
class StorefrontTest {
    static final String PASSWORD = "12345678";
    static final String GOOD_CARD = "4242 4242 4242 4242";

    @Autowired MockMvc mvc;
    @Autowired Flyway flyway;
    @Autowired SeedService seeds;
    @Autowired UserRepository users;
    @Autowired ProductRepository products;
    @Autowired StoreOrderRepository orders;
    @Autowired CartService cart;
    @Autowired CheckoutService checkout;
    @Autowired ShippingService shipping;
    @Autowired ReturnService returns;
    @Autowired InventoryService inventory;
    @Autowired PricingService pricing;
    @Autowired AccountService accounts;
    @Autowired CouponRepository coupons;
    @Autowired StockMovementRepository movements;
    @Autowired FavoriteRepository favorites;
    @Autowired ReturnRequestRepository returnRequests;
    @Autowired PlatformTransactionManager transactions;

    @BeforeEach
    void freshData() {
        flyway.clean();
        flyway.migrate();
        seeds.seed(PASSWORD);
    }

    User account(String name) {
        return users.findByEmailIgnoreCase(name + "@storefront.example").orElseThrow();
    }

    Product product(String slug) {
        return products.findBySlug(slug).orElseThrow();
    }

    Long address(User owner) {
        return accounts.addresses(owner).get(0).getId();
    }

    StoreOrder buy(User user, String slug, int quantity, String key, String coupon) {
        cart.add(user, product(slug).getId(), quantity);
        return checkout.placeOrder(user, address(user), GOOD_CARD, key, coupon);
    }

    @Test
    void registrationShowsRuleMessagesAndRejectsDuplicates() throws Exception {
        mvc.perform(post("/register").with(csrf()).param("name", "Zed").param("email", "zed@example.com").param("password", "abc12345").param("confirm", "abc12345"))
                .andExpect(status().is(422)).andExpect(content().string(org.hamcrest.Matchers.containsString("Use 8 to 64 digits (0-9) only")))
                .andExpect(content().string(org.hamcrest.Matchers.containsString("value=\"zed@example.com\"")));
        mvc.perform(post("/register").with(csrf()).param("name", "Zed").param("email", "alice@storefront.example").param("password", PASSWORD).param("confirm", PASSWORD))
                .andExpect(status().is(422)).andExpect(content().string(org.hamcrest.Matchers.containsString("An account with this email already exists.")));
        mvc.perform(post("/register").with(csrf()).param("name", "Zed").param("email", "zed@example.com").param("password", PASSWORD).param("confirm", PASSWORD))
                .andExpect(redirectedUrl("/"));
        assertThat(users.findByEmailIgnoreCase("zed@example.com")).isPresent();
    }

    @Test
    void loginGivesOneGenericMessageForUnknownAccountAndWrongPassword() throws Exception {
        for (String[] attempt : new String[][] {{"nobody@example.com", PASSWORD}, {"alice@storefront.example", "99999999"}}) {
            mvc.perform(post("/login").with(csrf()).param("email", attempt[0]).param("password", attempt[1]))
                    .andExpect(status().is(422)).andExpect(content().string(org.hamcrest.Matchers.containsString("Email or password is incorrect.")));
        }
        mvc.perform(post("/login").with(csrf()).param("email", "not-an-email").param("password", ""))
                .andExpect(status().is(422)).andExpect(content().string(org.hamcrest.Matchers.containsString("Enter a valid email address")));
        mvc.perform(post("/login").with(csrf()).param("email", "alice@storefront.example").param("password", PASSWORD)).andExpect(redirectedUrl("/"));
    }

    @Test
    void anonymousUsersAreSentToLoginAndOtherCustomersGet403() throws Exception {
        mvc.perform(get("/orders")).andExpect(status().is3xxRedirection()).andExpect(redirectedUrl("/login"));
        Long aliceOrder = orders.findByUserOrderByIdDesc(account("alice")).get(0).getId();
        mvc.perform(get("/orders/" + aliceOrder).with(user("bruno@storefront.example").roles("CUSTOMER"))).andExpect(status().isForbidden());
        mvc.perform(get("/orders/" + aliceOrder).with(user("alice@storefront.example").roles("CUSTOMER"))).andExpect(status().isOk());
        mvc.perform(get("/orders/" + aliceOrder).with(user("sam.support@storefront.example").roles("SUPPORT"))).andExpect(status().isOk());
        mvc.perform(get("/orders/999999").with(user("alice@storefront.example").roles("CUSTOMER"))).andExpect(status().isNotFound());
        mvc.perform(get("/admin").with(user("alice@storefront.example").roles("CUSTOMER"))).andExpect(status().isForbidden());
        mvc.perform(get("/admin/products").with(user("sam.support@storefront.example").roles("SUPPORT"))).andExpect(status().isForbidden());
    }

    @Test
    void catalogSearchFiltersSortsAndPaginates() throws Exception {
        mvc.perform(get("/").param("q", "pen")).andExpect(status().isOk()).andExpect(content().string(org.hamcrest.Matchers.containsString("Fountain Pen")));
        mvc.perform(get("/").param("q", "zzzz")).andExpect(content().string(org.hamcrest.Matchers.containsString("No products match")));
        mvc.perform(get("/").param("inStock", "true").param("category", "stationery"))
                .andExpect(content().string(org.hamcrest.Matchers.not(org.hamcrest.Matchers.containsString("Brass Pencil Case"))));
        assertThat(product("brass-pencil-case").getStock()).isZero();
        mvc.perform(get("/").param("page", "1")).andExpect(status().isOk());
        mvc.perform(get("/products/nope")).andExpect(status().isNotFound());
    }

    @Test
    void cartRejectsOverStockAndMembersOnlyAndGuestCartMergesOnLogin() throws Exception {
        Product ink = product("archival-ink-set");
        Product kettle = product("pour-over-kettle");
        mvc.perform(post("/cart/add").with(csrf()).param("productId", "" + ink.getId()).param("quantity", "1")).andExpect(status().is3xxRedirection())
                .andExpect(org.springframework.test.web.servlet.result.MockMvcResultMatchers.flash().attribute("error", "Archival Ink Set is for members only."));
        MockHttpSession session = new MockHttpSession();
        mvc.perform(post("/cart/add").session(session).with(csrf()).param("productId", "" + kettle.getId()).param("quantity", "50"))
                .andExpect(org.springframework.test.web.servlet.result.MockMvcResultMatchers.flash().attribute("error", "Only 8 of Pour-over Kettle in stock."));
        mvc.perform(post("/cart/add").session(session).with(csrf()).param("productId", "" + kettle.getId()).param("quantity", "5"));
        User alice = account("alice");
        cart.add(alice, kettle.getId(), 5);
        mvc.perform(post("/login").session(session).with(csrf()).param("email", "alice@storefront.example").param("password", PASSWORD)).andExpect(redirectedUrl("/"));
        assertThat(cart.lines(alice)).singleElement().satisfies(line -> assertThat(line.quantity()).isEqualTo(8));
        assertThatThrownBy(() -> cart.update(alice, kettle.getId(), 100)).hasMessage("Enter a number from 0 to 99.");
    }

    @Test
    void favoritesArePerAccountAndCanBeRemoved() throws Exception {
        Product mug = product("enamel-mug");
        var asAlice = user("alice@storefront.example").roles("CUSTOMER");
        mvc.perform(post("/favorites/" + mug.getId()).with(asAlice).with(csrf())).andExpect(status().is3xxRedirection());
        assertThat(favorites.findByUserAndProduct(account("alice"), mug)).isPresent();
        assertThat(favorites.findByUserAndProduct(account("bruno"), mug)).isEmpty();
        mvc.perform(get("/favorites").with(asAlice)).andExpect(content().string(org.hamcrest.Matchers.containsString("Enamel Mug")));
        mvc.perform(post("/favorites/" + mug.getId() + "/remove").with(asAlice).with(csrf()));
        assertThat(favorites.findByUserAndProduct(account("alice"), mug)).isEmpty();
        mvc.perform(get("/").param("q", "mug")).andExpect(content().string(org.hamcrest.Matchers.containsString("Log in to save favorites")));
    }

    @Test
    void checkoutRetryReturnsTheFirstOrderWithoutASecondChargeOrSale() throws Exception {
        User alice = account("alice");
        int before = product("pour-over-kettle").getStock();
        StoreOrder first = buy(alice, "pour-over-kettle", 1, "retry-key", null);
        StoreOrder second = checkout.placeOrder(alice, address(alice), GOOD_CARD, "retry-key", null);
        assertThat(second.getId()).isEqualTo(first.getId());
        assertThat(product("pour-over-kettle").getStock()).isEqualTo(before - 1);
        assertThat(orders.findByUserOrderByIdDesc(alice)).hasSize(2);
        assertThat(movements.findByProductOrderById(product("pour-over-kettle"))).extracting(StockMovement::getReason).containsExactly("restock", "sale");
        assertThat(Files.list(Path.of("target/test-mail")).count()).isPositive();
    }

    @Test
    void declinedCardRollsBackStockOrderAndCouponUse() {
        User alice = account("alice");
        int before = product("walnut-cutting-board").getStock();
        cart.add(alice, product("walnut-cutting-board").getId(), 2);
        assertThatThrownBy(() -> checkout.placeOrder(alice, address(alice), "4000 0000 0000 0002", "declined", "WELCOME10")).hasMessage("Your card was declined.");
        assertThat(product("walnut-cutting-board").getStock()).isEqualTo(before);
        assertThat(orders.findByIdempotencyKey("declined")).isEmpty();
        assertThat(coupons.findByCodeIgnoreCase("WELCOME10").orElseThrow().getRedemptions()).isZero();
        assertThat(cart.lines(alice)).hasSize(1);
    }

    @Test
    void couponRejectionsEachHaveTheirOwnMessage() {
        User alice = account("alice");
        cart.add(alice, product("enamel-mug").getId(), 1);
        assertThatThrownBy(() -> checkout.placeOrder(alice, address(alice), GOOD_CARD, "k1", "NOPE")).hasMessage("That coupon code does not exist.");
        assertThatThrownBy(() -> checkout.placeOrder(alice, address(alice), GOOD_CARD, "k2", "EXPIRED5")).hasMessage("That coupon has expired.");
        assertThatThrownBy(() -> checkout.placeOrder(alice, address(alice), GOOD_CARD, "k3", "PLUS15")).hasMessage("That coupon is for members only.");
        assertThatThrownBy(() -> checkout.placeOrder(alice, address(alice), GOOD_CARD, "k4", "BIG20")).hasMessage("Spend at least $100.00 to use that coupon.");
        StoreOrder order = checkout.placeOrder(alice, address(alice), GOOD_CARD, "k5", "WELCOME10");
        assertThat(order.getDiscountCents()).isEqualTo(120);
        cart.add(alice, product("enamel-mug").getId(), 1);
        assertThatThrownBy(() -> checkout.placeOrder(alice, address(alice), GOOD_CARD, "k6", "WELCOME10")).hasMessage("You have already used that coupon.");
        Coupon limited = coupons.findByCodeIgnoreCase("BIG20").orElseThrow();
        limited.setMaxRedemptions(0);
        coupons.save(limited);
        User bruno = account("bruno");
        cart.add(bruno, product("compact-tent").getId(), 1);
        assertThatThrownBy(() -> checkout.placeOrder(bruno, address(bruno), GOOD_CARD, "k7", "BIG20")).hasMessage("That coupon has reached its usage limit.");
    }

    @Test
    void membersGetDiscountAndFreeShipping() {
        StoreOrder order = buy(account("bruno"), "enamel-mug", 2, "member-order", null);
        assertThat(order.getSubtotalCents()).isEqualTo(2400);
        assertThat(order.getDiscountCents()).isEqualTo(240);
        assertThat(order.getShippingCents()).isZero();
        assertThat(order.getTotalCents()).isEqualTo(2160);
        assertThat(buy(account("alice"), "enamel-mug", 1, "plain-order", null).getShippingCents()).isEqualTo(500);
    }

    @Test
    void shipmentMovesOneStepAtATimeAndCancellationOnlyBeforeDispatch() {
        User alice = account("alice");
        int before = product("fountain-pen").getStock();
        StoreOrder order = buy(alice, "fountain-pen", 1, "ship", null);
        // The service reloads the order under its lock, so read results from the returned entity.
        assertThat(shipping.advance(order).getStatus()).isEqualTo(OrderStatus.PACKED);
        assertThat(shipping.advance(order).getTrackingNumber()).startsWith("TRK");
        assertThatThrownBy(() -> shipping.cancel(order)).hasMessage("Only orders that have not been dispatched can be cancelled.");
        assertThat(shipping.advance(order).getStatus()).isEqualTo(OrderStatus.DELIVERED);
        assertThatThrownBy(() -> shipping.advance(order)).isInstanceOf(StoreException.class);
        assertThat(inTx(() -> orders.findById(order.getId()).orElseThrow().getEvents().size())).isEqualTo(4);
        StoreOrder cancelled = buy(alice, "fountain-pen", 1, "cancel", null);
        assertThat(product("fountain-pen").getStock()).isEqualTo(before - 2);
        assertThat(shipping.cancel(cancelled).getRefundedCents()).isEqualTo(cancelled.getTotalCents());
        assertThat(product("fountain-pen").getStock()).isEqualTo(before - 1);
    }

    @Test
    void partialReturnRefundsProRataMinusFeeAndApprovalRestocks() {
        StoreOrder order = buy(account("bruno"), "enamel-mug", 2, "return-me", null);
        for (int i = 0; i < 3; i++) {
            shipping.advance(order);
        }
        OrderLine line = order.getLines().get(0);
        assertThatThrownBy(() -> returns.request(order, Map.of(line.getId(), 3))).hasMessageContaining("at most 2");
        assertThatThrownBy(() -> returns.request(order, Map.of())).hasMessage("Choose at least one item to return.");
        ReturnRequest request = returns.request(order, Map.of(line.getId(), 1));
        // 1200 paid-share (2160 of 2400 goods) = 1080, minus the 10% restocking fee of policy v2.
        assertThat(request.getRefundCents()).isEqualTo(972);
        int stock = product("enamel-mug").getStock();
        returns.approve(request);
        assertThat(product("enamel-mug").getStock()).isEqualTo(stock + 1);
        assertThat(orders.findById(order.getId()).orElseThrow().getRefundedCents()).isEqualTo(972);
        assertThatThrownBy(() -> returns.approve(request)).hasMessage("That return has already been decided.");
    }

    @Test
    @org.springframework.transaction.annotation.Transactional
    void returnsNeedDeliveryAndRespectTheOrdersPolicyWindow() {
        StoreOrder pending = buy(account("alice"), "enamel-mug", 1, "early", null);
        assertThatThrownBy(() -> returns.request(pending, Map.of(pending.getLines().get(0).getId(), 1))).hasMessage("Only delivered orders can be returned.");
        StoreOrder sample = orders.findByUserOrderByIdDesc(account("alice")).get(1);
        sample.setDeliveredAt(sample.getDeliveredAt().minusDays(31));
        orders.saveAndFlush(sample);
        assertThatThrownBy(() -> returns.request(sample, Map.of(sample.getLines().get(0).getId(), 1))).hasMessage("The 30-day return window has closed.");
    }

    @Test
    void stockNeverGoesNegativeAndManagersRestockThroughTheAdminPage() throws Exception {
        Product tent = product("compact-tent");
        assertThatThrownBy(() -> cart.add(account("alice"), tent.getId(), 3)).hasMessage("Only 2 of Compact Tent in stock.");
        mvc.perform(post("/admin/products/" + tent.getId() + "/restock").param("quantity", "5").with(csrf()).with(user("maria.manager@storefront.example").roles("MANAGER")))
                .andExpect(redirectedUrl("/admin/products"));
        assertThat(product("compact-tent").getStock()).isEqualTo(7);
        assertThat(movements.findByProductOrderById(tent)).extracting(StockMovement::getReason).containsExactly("restock", "restock");
        mvc.perform(post("/admin/products/" + tent.getId() + "/restock").param("quantity", "0").with(csrf()).with(user("maria.manager@storefront.example").roles("MANAGER")))
                .andExpect(status().is3xxRedirection());
        assertThat(product("compact-tent").getStock()).isEqualTo(7);
    }

    @Test
    void addressesKeepExactlyOneDefaultAndSeedingIsRepeatable() {
        User alice = account("alice");
        accounts.addAddress(alice, "9 Hill Road", "Portville", "40200");
        Long second = accounts.addresses(alice).get(1).getId();
        accounts.makeDefault(alice, second);
        assertThat(accounts.addresses(alice)).filteredOn(Address::isDefaultAddress).singleElement().extracting(Address::getId).isEqualTo(second);
        assertThatThrownBy(() -> accounts.makeDefault(alice, 999999L)).hasMessage("That address is not yours.");
        seeds.seed(PASSWORD);
        assertThat(products.count()).isEqualTo(12);
        assertThat(orders.findByUserOrderByIdDesc(alice)).hasSize(1);
        assertThatThrownBy(() -> seeds.seed("abc")).hasMessageContaining("Use 8 to 64 digits");
    }

    <T> T inTx(Supplier<T> work) {
        return new TransactionTemplate(transactions).execute(status -> work.get());
    }

    /** Runs the tasks at the same moment on separate threads, each with its own stale snapshot, and returns the outcomes. */
    <T> List<Object> race(int threads, java.util.function.IntFunction<Callable<T>> task) throws Exception {
        ExecutorService pool = Executors.newFixedThreadPool(threads);
        CountDownLatch start = new CountDownLatch(1);
        List<Callable<Object>> jobs = new ArrayList<>();
        for (int i = 0; i < threads; i++) {
            Callable<T> work = task.apply(i);
            jobs.add(() -> {
                start.await();
                try {
                    return work.call();
                } catch (StoreException e) {
                    return e;
                }
            });
        }
        List<Future<Object>> futures = new ArrayList<>();
        jobs.forEach(j -> futures.add(pool.submit(j)));
        start.countDown();
        List<Object> results = new ArrayList<>();
        for (Future<Object> f : futures) {
            results.add(f.get(60, TimeUnit.SECONDS));
        }
        pool.shutdown();
        return results;
    }

    StoreOrder freshOrder(Long id) {
        return inTx(() -> {
            StoreOrder order = orders.findById(id).orElseThrow();
            order.getLines().size();
            return order;
        });
    }

    ReturnRequest freshRequest(Long id) {
        return inTx(() -> {
            ReturnRequest request = returnRequests.findById(id).orElseThrow();
            request.getLines().size();
            return request;
        });
    }

    Long deliveredSampleOrder() {
        return orders.findByUserOrderByIdDesc(account("alice")).get(0).getId();
    }

    Long mugLineId(Long orderId) {
        return inTx(() -> orders.findById(orderId).orElseThrow().getLines().stream().filter(l -> l.getProductName().equals("Enamel Mug")).findFirst().orElseThrow().getId());
    }

    @Test
    void parallelReturnRequestsReserveOnlyTheRemainingDeliveredQuantity() throws Exception {
        Long orderId = deliveredSampleOrder();
        Long mugLine = mugLineId(orderId);
        List<Object> results = race(8, i -> () -> returns.request(freshOrder(orderId), Map.of(mugLine, 1)));
        // The sample order has two mugs, so exactly two single-unit requests can win.
        assertThat(results).filteredOn(r -> r instanceof ReturnRequest).hasSize(2);
        assertThat(results).filteredOn(r -> r instanceof StoreException).hasSize(6);
        inTx(() -> {
            StoreOrder order = orders.findById(orderId).orElseThrow();
            assertThat(order.getLines().stream().filter(l -> l.getId().equals(mugLine)).findFirst().orElseThrow().getReturnedQuantity()).isEqualTo(2);
            assertThat(returnRequests.findByOrderOrderById(order).stream().flatMap(r -> r.getLines().stream()).mapToInt(ReturnLine::getQuantity).sum()).isEqualTo(2);
            return null;
        });
    }

    @Test
    void parallelApprovalsApplyTheRefundAndStockCreditExactlyOnce() throws Exception {
        Long orderId = deliveredSampleOrder();
        Long requestId = returns.request(freshOrder(orderId), Map.of(mugLineId(orderId), 1)).getId();
        int stock = product("enamel-mug").getStock();
        long refund = freshRequest(requestId).getRefundCents();
        List<Object> results = race(8, i -> () -> returns.approve(freshRequest(requestId)));
        assertThat(results).filteredOn(r -> r instanceof ReturnRequest).hasSize(1);
        assertThat(results).filteredOn(r -> r instanceof StoreException).hasSize(7);
        assertThat(orders.findById(orderId).orElseThrow().getRefundedCents()).isEqualTo(refund);
        assertThat(product("enamel-mug").getStock()).isEqualTo(stock + 1);
        assertThat(movements.findByProductOrderById(product("enamel-mug"))).filteredOn(m -> m.getReason().equals("return")).hasSize(1);
    }

    @Test
    void approveAndRejectRacingLeaveOneConsistentOutcome() throws Exception {
        Long orderId = deliveredSampleOrder();
        Long mugLine = mugLineId(orderId);
        Long requestId = returns.request(freshOrder(orderId), Map.of(mugLine, 2)).getId();
        int stock = product("enamel-mug").getStock();
        List<Object> results = race(6, i -> i % 2 == 0 ? () -> returns.approve(freshRequest(requestId)) : () -> returns.reject(freshRequest(requestId)));
        assertThat(results).filteredOn(r -> r instanceof ReturnRequest).hasSize(1);
        ReturnRequest decided = freshRequest(requestId);
        StoreOrder order = freshOrder(orderId);
        int returned = order.getLines().stream().filter(l -> l.getId().equals(mugLine)).findFirst().orElseThrow().getReturnedQuantity();
        if (decided.getStatus() == ReturnStatus.APPROVED) {
            assertThat(order.getRefundedCents()).isEqualTo(decided.getRefundCents()).isPositive();
            assertThat(product("enamel-mug").getStock()).isEqualTo(stock + 2);
            assertThat(returned).isEqualTo(2);
        } else {
            assertThat(decided.getStatus()).isEqualTo(ReturnStatus.REJECTED);
            assertThat(order.getRefundedCents()).isZero();
            assertThat(product("enamel-mug").getStock()).isEqualTo(stock);
            assertThat(returned).isZero();
        }
    }

    void assertStockReconcilesWithMovements() {
        for (Product p : products.findAll()) {
            assertThat(movements.findByProductOrderById(p).stream().mapToInt(StockMovement::getDelta).sum()).as("movements of " + p.getName()).isEqualTo(p.getStock());
        }
    }

    @Test
    void parallelRestocksFromStaleSnapshotsAllLandAndReconcile() throws Exception {
        Product mug = product("enamel-mug");
        int before = mug.getStock();
        List<Object> results = race(8, i -> () -> {
            inventory.adjust(mug, 5, "restock", "parallel");
            return "ok";
        });
        assertThat(results).containsOnly("ok");
        assertThat(product("enamel-mug").getStock()).isEqualTo(before + 40);
        assertStockReconcilesWithMovements();
    }

    @Test
    void cancellingTheSameOrderInParallelReleasesStockOnce() throws Exception {
        StoreOrder pending = buy(account("alice"), "enamel-mug", 2, "to-cancel", null);
        int before = product("enamel-mug").getStock();
        List<Object> results = race(6, i -> () -> shipping.cancel(freshOrder(pending.getId())));
        assertThat(results).filteredOn(r -> r instanceof StoreOrder).hasSize(1);
        assertThat(product("enamel-mug").getStock()).isEqualTo(before + 2);
        assertThat(freshOrder(pending.getId()).getRefundedCents()).isEqualTo(pending.getTotalCents());
        assertStockReconcilesWithMovements();
    }

    @Test
    void mixedStockMutatorsInParallelKeepStockEqualToTheMovementLedger() throws Exception {
        User alice = account("alice");
        User bruno = account("bruno");
        Long mugId = product("enamel-mug").getId();
        StoreOrder toCancel = buy(alice, "enamel-mug", 2, "mixed-cancel", null);
        Long sampleId = orders.findByUserOrderByIdDesc(alice).stream().filter(o -> o.getStatus() == OrderStatus.DELIVERED).findFirst().orElseThrow().getId();
        Long returnId = returns.request(freshOrder(sampleId), Map.of(mugLineId(sampleId), 1)).getId();
        cart.add(alice, mugId, 1);
        cart.add(bruno, mugId, 1);
        int before = product("enamel-mug").getStock();
        List<Object> results = this.<Object>race(8, i -> switch (i) {
            case 0 -> () -> checkout.placeOrder(alice, address(alice), GOOD_CARD, "mixed-a", null);
            case 1 -> () -> checkout.placeOrder(bruno, address(bruno), GOOD_CARD, "mixed-b", null);
            case 2 -> () -> shipping.cancel(freshOrder(toCancel.getId()));
            case 3 -> () -> returns.approve(freshRequest(returnId));
            default -> () -> {
                inventory.adjust(product("enamel-mug"), 3, "restock", "mixed");
                return "ok";
            };
        });
        assertThat(results).noneMatch(r -> r instanceof Throwable);
        assertStockReconcilesWithMovements();
        // two sales, two released by the cancellation, one returned unit, four restocks of three
        assertThat(product("enamel-mug").getStock()).as(movements.findByProductOrderById(product("enamel-mug")).stream().map(m -> m.getReason() + ":" + m.getDelta() + ":" + m.getReference()).toList().toString())
                .isEqualTo(before - 2 + 2 + 1 + 12);
        assertStockReconcilesWithMovements();
    }

    @Test
    void adminPagesRenderForManagersAndSupportWithOrdersPresent() throws Exception {
        var manager = user("maria.manager@storefront.example").roles("MANAGER");
        Long orderId = deliveredSampleOrder();
        mvc.perform(get("/admin").with(manager)).andExpect(status().isOk()).andExpect(content().string(org.hamcrest.Matchers.containsString("#" + orderId)));
        mvc.perform(get("/admin").param("status", "DELIVERED").param("q", "alice").with(manager)).andExpect(status().isOk());
        for (String page : List.of("/admin/products", "/admin/returns", "/admin/promotions")) {
            mvc.perform(get(page).with(manager)).andExpect(status().isOk());
        }
        mvc.perform(get("/admin").with(user("sam.support@storefront.example").roles("SUPPORT"))).andExpect(status().isOk());
    }

    @Test
    void returnNavigationKeepsOnlyLocalSingleSlashPaths() {
        assertThat(back("http://localhost/cart?page=2")).isEqualTo("redirect:/cart?page=2");
        assertThat(back("/products/enamel-mug")).isEqualTo("redirect:/products/enamel-mug");
        for (String referer : List.of("https://other.example/cart", "http://localhost//other.example/x", "https://other.example//x", "http://localhost/a\\b", "not a uri")) {
            assertThat(back(referer)).as(referer).isEqualTo("redirect:/fallback");
        }
        assertThat(Redirects.back(new MockHttpServletRequest(), "/fallback")).isEqualTo("redirect:/fallback");
    }

    String back(String referer) {
        MockHttpServletRequest request = new MockHttpServletRequest();
        request.addHeader("Referer", referer);
        return Redirects.back(request, "/fallback");
    }

    @Test
    void aCouponWithOneRedemptionLeftIsConsumedByExactlyOneParallelCheckout() throws Exception {
        Coupon coupon = coupons.findByCodeIgnoreCase("WELCOME10").orElseThrow();
        coupon.setMaxRedemptions(1);
        coupons.save(coupon);
        List<User> buyers = new ArrayList<>();
        // Different products per buyer, so the product locks do not already serialize the checkouts.
        List<String> slugs = List.of("dot-grid-notebook", "fountain-pen", "enamel-mug", "pour-over-kettle", "walnut-cutting-board", "trail-water-bottle");
        for (int i = 0; i < 6; i++) {
            User buyer = accounts.register("Buyer " + i, "buyer" + i + "@example.com", PASSWORD, Role.CUSTOMER);
            accounts.addAddress(buyer, "1 Test Road", "Portville", "40100");
            cart.add(buyer, product(slugs.get(i)).getId(), 1);
            buyers.add(buyer);
        }
        List<Object> results = race(6, i -> () -> checkout.placeOrder(buyers.get(i), address(buyers.get(i)), GOOD_CARD, "coupon-race-" + i, "WELCOME10"));
        assertThat(results).filteredOn(r -> r instanceof StoreException).extracting(r -> ((StoreException) r).getMessage()).containsOnly("That coupon has reached its usage limit.");
        assertThat(results).filteredOn(r -> r instanceof StoreOrder).hasSize(1);
        assertThat(coupons.findByCodeIgnoreCase("WELCOME10").orElseThrow().getRedemptions()).isEqualTo(1);
        assertThat(orders.findAll()).filteredOn(o -> "WELCOME10".equals(o.getCouponCode())).hasSize(1);
        assertStockReconcilesWithMovements();
    }

    @Test
    void repeatedAddsCannotPushACartLineAboveTheQuantityLimit() {
        User alice = account("alice");
        Product notebook = product("dot-grid-notebook");
        inventory.adjust(notebook, 200, "restock", "test");
        cart.add(alice, notebook.getId(), 60);
        assertThatThrownBy(() -> cart.add(alice, notebook.getId(), 50)).hasMessage("You can have at most 99 of one item in your cart.");
        cart.add(alice, notebook.getId(), 39);
        assertThat(cart.lines(alice)).singleElement().satisfies(line -> assertThat(line.quantity()).isEqualTo(99));
        assertThatThrownBy(() -> cart.add(alice, notebook.getId(), 1)).hasMessage("You can have at most 99 of one item in your cart.");
        assertThatThrownBy(() -> cart.update(alice, notebook.getId(), 100)).hasMessage("Enter a number from 0 to 99.");
    }
}
