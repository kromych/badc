// An asm block adds the two operands with the target's own instruction,
// chosen by the compile-time switch on env::ARCH_TYPE; any other
// architecture adds in C3.
module ia;
import std::io;

fn ulong add_via_asm(ulong a, ulong b)
{
	ulong out = a;
	$switch env::ARCH_TYPE:
		$case X86_64:
			asm { addq out, b; }
		$case AARCH64:
			asm { add out, out, b; }
		$default:
			out += b;
	$endswitch
	return out;
}

fn int main()
{
	io::printfn("20 + 22 = %d", add_via_asm(20, 22));
	return 0;
}
