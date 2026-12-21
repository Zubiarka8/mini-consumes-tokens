package example.storefront.config;

import example.storefront.repository.UserRepository;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.security.config.annotation.web.builders.HttpSecurity;
import org.springframework.security.core.authority.AuthorityUtils;
import org.springframework.security.core.userdetails.UserDetailsService;
import org.springframework.security.core.userdetails.UsernameNotFoundException;
import org.springframework.security.crypto.factory.PasswordEncoderFactories;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.security.web.SecurityFilterChain;
import org.springframework.security.web.authentication.LoginUrlAuthenticationEntryPoint;

/** Anonymous visitors are redirected to the login page; wrong-role users get the 403 page. Login itself is in AuthController. */
@Configuration
public class SecurityConfig {
    @Bean
    SecurityFilterChain filterChain(HttpSecurity http) throws Exception {
        http.authorizeHttpRequests(auth -> auth
                .requestMatchers("/profile/**", "/favorites/**", "/checkout/**", "/orders/**", "/membership/join").authenticated()
                .requestMatchers("/admin/products/**", "/admin/returns/**", "/admin/promotions/**").hasRole("MANAGER")
                .requestMatchers("/admin/**").hasAnyRole("SUPPORT", "MANAGER")
                .anyRequest().permitAll())
            .exceptionHandling(e -> e
                .authenticationEntryPoint(new LoginUrlAuthenticationEntryPoint("/login"))
                .accessDeniedHandler((request, response, denied) -> response.sendError(403)))
            .logout(logout -> logout.logoutUrl("/logout").logoutSuccessUrl("/"));
        return http.build();
    }

    @Bean
    PasswordEncoder passwordEncoder() {
        return PasswordEncoderFactories.createDelegatingPasswordEncoder();
    }

    @Bean
    UserDetailsService userDetailsService(UserRepository users) {
        return email -> users.findByEmailIgnoreCase(email)
                .map(u -> new org.springframework.security.core.userdetails.User(u.getEmail(), u.getPasswordHash(), AuthorityUtils.createAuthorityList("ROLE_" + u.getRole())))
                .orElseThrow(() -> new UsernameNotFoundException(email));
    }
}
