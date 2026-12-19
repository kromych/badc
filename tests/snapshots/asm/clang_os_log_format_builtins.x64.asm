
clang_os_log_format_builtins.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x28, %rsp
               	movw	$0x0, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x2, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x1122334404000100, %rax # imm = 0x1122334404000100
               	movq	%rax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1fbffff00, %rax     # imm = 0xFFFFFFFE04000100
               	movq	%rax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x11111111f7ffff00, %rax # imm = 0xEEEEEEEE08000100
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x4000000000000000, %rax # imm = 0x4000000000000000
               	movq	%rax, 0x14(%rsp)
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x11111111f7ffff00, %rax # imm = 0xEEEEEEEE08000100
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x102030405060708, %rax # imm = 0x102030405060708
               	movq	%rax, 0x14(%rsp)
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8200102, 0x10(%rsp)  # imm = 0x8200102
               	movq	$0x1234, 0x14(%rsp)     # imm = 0x1234
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8220102, 0x10(%rsp)  # imm = 0x8220102
               	movq	$0x1234, 0x14(%rsp)     # imm = 0x1234
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x704010101, %rax      # imm = 0x704010101
               	movq	%rax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8250103, 0x10(%rsp)  # imm = 0x8250103
               	movq	$0x1234, 0x14(%rsp)     # imm = 0x1234
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x504100202, %rax      # imm = 0x504100202
               	movq	%rax, 0x8(%rsp)
               	movw	$0x820, 0x10(%rsp)      # imm = 0x820
               	movq	$0x1234, 0x12(%rsp)     # imm = 0x1234
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x12, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x1004110203, %rax     # imm = 0x1004110203
               	movq	%rax, 0x8(%rsp)
               	movw	$0x821, 0x10(%rsp)      # imm = 0x821
               	movq	$0x1234, 0x12(%rsp)     # imm = 0x1234
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x12, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x304100202, %rax      # imm = 0x304100202
               	movq	%rax, 0x8(%rsp)
               	movw	$0x830, 0x10(%rsp)      # imm = 0x830
               	movq	$0x99, 0x12(%rsp)
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x12, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x620102, 0x18(%rsp)   # imm = 0x620102
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x626108700202, %rax   # imm = 0x626108700202
               	movq	%rax, 0x8(%rsp)
               	movl	$0x0, 0x10(%rsp)
               	movw	$0x402, 0x14(%rsp)      # imm = 0x402
               	movl	$0x1, 0x16(%rsp)
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x12, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x404000301, %rax      # imm = 0x404000301
               	movq	%rax, 0x8(%rsp)
               	movabsq	$0x401000000050400, %rax # imm = 0x401000000050400
               	movq	%rax, 0x10(%rsp)
               	movl	$0x6, 0x18(%rsp)
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x14, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0xeeeeeeee, 0x18(%rsp) # imm = 0xEEEEEEEE
               	movabsq	$0x804000200, %rax      # imm = 0x804000200
               	movq	%rax, 0x10(%rsp)
               	movw	$0x400, 0x18(%rsp)      # imm = 0x400
               	movl	$0x9, 0x1a(%rsp)
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xe, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8300102, 0x10(%rsp)  # imm = 0x8300102
               	movq	$0x99, 0x14(%rsp)
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x104000100, %rax      # imm = 0x104000100
               	movq	%rax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x104000100, %rax      # imm = 0x104000100
               	movq	%rax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x1(%rax), %ecx
               	leal	0x1(%rcx), %eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	andl	$0xff, %ecx
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	andl	$0xff, %eax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, <rip> # <addr>
               	addq	$0x28, %rsp
               	retq
