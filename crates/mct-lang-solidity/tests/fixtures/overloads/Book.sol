// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {Journal, Ledger} from "./Ledger.sol";

library Sums {
    function twice(uint256 amount) internal pure returns (uint256) {
        return amount * 2;
    }
}

contract Book is Ledger {
    using Sums for uint256;

    event Posted(uint256 amount);

    uint256 private stored;

    function post(uint256 amount) internal {
        emit Posted(amount);
    }

    function note(uint256 amount) internal override {
        super.note(amount);
    }

    function inherited(address who) external {
        post(who);
        emit Posted(who);
    }

    function own(uint amount) external {
        post(amount);
        post(stored);
        post(7);
        note(Sums.twice(amount));
        note(amount);
    }

    function unclear(uint256[] memory list) external {
        post(list[0]);
    }
}

contract Page is Journal {
    function bare(address who) external {
        post(who);
    }

    function above(address who) external {
        super.post(who);
    }

    function named(bool flag) external {
        Journal.post(flag);
    }
}
