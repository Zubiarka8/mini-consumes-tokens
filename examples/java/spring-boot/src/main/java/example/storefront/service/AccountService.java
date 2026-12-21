package example.storefront.service;

import example.storefront.domain.*;
import example.storefront.repository.*;
import example.storefront.support.StoreException;
import java.util.List;
import lombok.RequiredArgsConstructor;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
@RequiredArgsConstructor
public class AccountService {
    private final UserRepository users;
    private final AddressRepository addresses;
    private final MembershipPlanRepository plans;
    private final PasswordEncoder encoder;
    private final PaymentGateway payments;

    @Transactional
    public User register(String name, String email, String password, Role role) {
        if (users.findByEmailIgnoreCase(email).isPresent()) {
            throw new StoreException("An account with this email already exists.", "email");
        }
        User user = new User();
        user.setName(name.trim());
        user.setEmail(email.trim().toLowerCase());
        user.setPasswordHash(encoder.encode(password));
        user.setRole(role);
        return users.save(user);
    }

    /** Null for an unknown account or a wrong password, so callers cannot tell which part failed. */
    public User authenticate(String email, String password) {
        return users.findByEmailIgnoreCase(email.trim()).filter(u -> encoder.matches(password, u.getPasswordHash())).orElse(null);
    }

    public List<Address> addresses(User user) {
        return addresses.findByUserOrderById(user);
    }

    /** The first address becomes the default; afterwards exactly one stays the default. */
    @Transactional
    public Address addAddress(User user, String line1, String city, String postalCode) {
        Address address = new Address();
        address.setUser(user);
        address.setLine1(line1.trim());
        address.setCity(city.trim());
        address.setPostalCode(postalCode.trim());
        address.setDefaultAddress(addresses.findByUserOrderById(user).isEmpty());
        return addresses.save(address);
    }

    @Transactional
    public void makeDefault(User user, Long addressId) {
        List<Address> all = addresses.findByUserOrderById(user);
        if (all.stream().noneMatch(a -> a.getId().equals(addressId))) {
            throw new StoreException("That address is not yours.");
        }
        all.forEach(a -> a.setDefaultAddress(a.getId().equals(addressId)));
        addresses.saveAll(all);
    }

    @Transactional
    public void join(User user, String planCode, String card) {
        MembershipPlan plan = plans.findByCode(planCode).orElseThrow(() -> new StoreException("Choose a membership plan.", "planCode"));
        payments.charge(card, plan.getMonthlyFeeCents());
        user.setPlan(plan);
        users.save(user);
    }
}
