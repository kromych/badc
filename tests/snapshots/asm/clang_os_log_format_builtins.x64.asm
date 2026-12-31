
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
               	movabsq	$0x102030405060708, %rdx # imm = 0x102030405060708
               	movabsq	$0x1122334404000100, %rax # imm = 0x1122334404000100
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rax
               	movabsq	$0x1122334404000100, %r11 # imm = 0x1122334404000100
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1fbffff00, %rax     # imm = 0xFFFFFFFE04000100
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rax
               	movabsq	$-0x1fbffff00, %r11     # imm = 0xFFFFFFFE04000100
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x11111111f7ffff00, %rax # imm = 0xEEEEEEEE08000100
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0x4000000000000000, %rax # imm = 0x4000000000000000
               	movq	%rax, 0x14(%rsp)
               	movq	0x10(%rsp), %rax
               	xorq	$0x8000100, %rax        # imm = 0x8000100
               	movl	0x18(%rsp), %ecx
               	xorq	$0x40000000, %rcx       # imm = 0x40000000
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x11111111f7ffff00, %rax # imm = 0xEEEEEEEE08000100
               	movq	%rax, 0x10(%rsp)
               	movq	%rdx, 0x14(%rsp)
               	movq	0x10(%rsp), %rax
               	movabsq	$0x506070808000100, %rcx # imm = 0x506070808000100
               	xorq	%rax, %rcx
               	movl	0x18(%rsp), %eax
               	xorq	$0x1020304, %rax        # imm = 0x1020304
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8200102, 0x10(%rsp)  # imm = 0x8200102
               	movq	$0x1234, 0x14(%rsp)     # imm = 0x1234
               	movq	0x10(%rsp), %rax
               	movabsq	$0x123408200102, %r11   # imm = 0x123408200102
               	xorq	%r11, %rax
               	movl	0x18(%rsp), %ecx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8220102, 0x10(%rsp)  # imm = 0x8220102
               	movq	$0x1234, 0x14(%rsp)     # imm = 0x1234
               	movq	0x10(%rsp), %rax
               	movabsq	$0x123408220102, %r11   # imm = 0x123408220102
               	xorq	%r11, %rax
               	movl	0x18(%rsp), %ecx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x704010101, %rax      # imm = 0x704010101
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rax
               	movabsq	$0x704010101, %r11      # imm = 0x704010101
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x8250103, 0x10(%rsp)  # imm = 0x8250103
               	movq	$0x1234, 0x14(%rsp)     # imm = 0x1234
               	movq	0x10(%rsp), %rax
               	movabsq	$0x123408250103, %r11   # imm = 0x123408250103
               	xorq	%r11, %rax
               	movl	0x18(%rsp), %ecx
               	orq	%rcx, %rax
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
               	movq	0x8(%rsp), %rax
               	movabsq	$0x504100202, %r11      # imm = 0x504100202
               	xorq	%r11, %rax
               	movq	0x10(%rsp), %rcx
               	xorq	$0x12340820, %rcx       # imm = 0x12340820
               	orq	%rcx, %rax
               	movzwq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rax # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rax, 0x10(%rsp)
               	movl	$0x11, %eax
               	movabsq	$0x1004110203, %rcx     # imm = 0x1004110203
               	movq	%rcx, 0x8(%rsp)
               	movw	$0x821, 0x10(%rsp)      # imm = 0x821
               	movq	$0x1234, 0x12(%rsp)     # imm = 0x1234
               	movq	0x8(%rsp), %rcx
               	movabsq	$0x1004110203, %r11     # imm = 0x1004110203
               	xorq	%r11, %rcx
               	movq	0x10(%rsp), %rdx
               	xorq	$0x12340821, %rdx       # imm = 0x12340821
               	orq	%rdx, %rcx
               	movzwq	0x18(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rcx # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rcx, 0x10(%rsp)
               	movabsq	$0x304100202, %rcx      # imm = 0x304100202
               	movq	%rcx, 0x8(%rsp)
               	movw	$0x830, 0x10(%rsp)      # imm = 0x830
               	movq	$0x99, 0x12(%rsp)
               	movq	0x8(%rsp), %rcx
               	movabsq	$0x304100202, %r11      # imm = 0x304100202
               	xorq	%r11, %rcx
               	movq	0x10(%rsp), %rdx
               	xorq	$0x990830, %rdx         # imm = 0x990830
               	orq	%rdx, %rcx
               	movzwq	0x18(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rcx # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rcx, 0x10(%rsp)
               	movabsq	$0x626108700202, %rcx   # imm = 0x626108700202
               	movq	%rcx, 0x8(%rsp)
               	movl	$0x0, 0x10(%rsp)
               	movw	$0x402, 0x14(%rsp)      # imm = 0x402
               	movl	$0x1, 0x16(%rsp)
               	movq	0x8(%rsp), %rcx
               	movabsq	$0x626108700202, %r11   # imm = 0x626108700202
               	xorq	%r11, %rcx
               	movq	0x10(%rsp), %rdx
               	movabsq	$0x1040200000000, %r11  # imm = 0x1040200000000
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	movzwq	0x18(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%esi, %esi
               	movabsq	$0x404000301, %rcx      # imm = 0x404000301
               	movq	%rcx, 0x8(%rsp)
               	movabsq	$0x401000000050400, %rcx # imm = 0x401000000050400
               	movq	%rcx, 0x10(%rsp)
               	movl	$0x6, 0x18(%rsp)
               	movq	0x8(%rsp), %rcx
               	movabsq	$0x404000301, %r11      # imm = 0x404000301
               	xorq	%r11, %rcx
               	movq	0x10(%rsp), %rdx
               	movabsq	$0x401000000050400, %r11 # imm = 0x401000000050400
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0xeeeeeeee, 0x18(%rsp) # imm = 0xEEEEEEEE
               	movabsq	$0x804000200, %rcx      # imm = 0x804000200
               	movq	%rcx, 0x10(%rsp)
               	movw	$0x400, 0x18(%rsp)      # imm = 0x400
               	movl	$0x9, 0x1a(%rsp)
               	movq	0x10(%rsp), %rcx
               	movabsq	$0x804000200, %r11      # imm = 0x804000200
               	xorq	%r11, %rcx
               	movq	0x16(%rsp), %rdx
               	movabsq	$0x904000000, %r11      # imm = 0x904000000
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x1111111111111112, %rcx # imm = 0xEEEEEEEEEEEEEEEE
               	movq	%rcx, 0x10(%rsp)
               	movl	$0x8300102, 0x10(%rsp)  # imm = 0x8300102
               	movq	$0x99, 0x14(%rsp)
               	movq	0x10(%rsp), %rcx
               	movabsq	$0x9908300102, %r11     # imm = 0x9908300102
               	xorq	%r11, %rcx
               	movl	0x18(%rsp), %edx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x104000100, %rax      # imm = 0x104000100
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rax
               	movabsq	$0x104000100, %r11      # imm = 0x104000100
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x104000100, %rax      # imm = 0x104000100
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rax
               	movabsq	$0x104000100, %r11      # imm = 0x104000100
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x1(%rax), %edx
               	leal	0x1(%rdx), %ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x2, %ecx
               	jne	<addr>
               	andl	$0xff, %edx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	andl	$0xff, %ecx
               	cmpl	$0x2, %ecx
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x1, <rip> # <addr>
               	movq	%rsi, %rax
               	addq	$0x28, %rsp
               	retq
