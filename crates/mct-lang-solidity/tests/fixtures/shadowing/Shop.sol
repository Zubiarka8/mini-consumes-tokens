// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {Order as Ticket, rate as cost, Tools as Kit} from "./Library.sol";
import * as Whole from "./Library.sol";

contract Plain {
    function plain() external pure returns (uint256) {
        Ticket memory ticket = Ticket(1);
        Kit.go();
        Whole.Tools.go();
        return ticket.id + cost();
    }
}

/// Declares its own `Ticket`, `cost`, `Kit` and `Whole`, which hide the
/// imports.
contract Shadow {
    struct Ticket {
        uint256 number;
    }

    struct Box {
        uint256 go;
    }

    Box internal Kit;
    Box internal Whole;

    function cost() internal pure returns (uint256) {
        return 2;
    }

    function shadowed() external view returns (uint256) {
        Ticket memory ticket = Ticket(1);
        return ticket.number + cost() + Kit.go + Whole.go;
    }
}
