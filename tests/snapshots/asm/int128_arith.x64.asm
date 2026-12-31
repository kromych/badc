
int128_arith.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	orq	%rax, %rcx
               	movq	<rip>, %rdx # <addr>
               	decq	%rdx
               	cmpq	$-0x1, %rdx
               	setb	%dil
               	movzbq	%dil, %rdi
               	testq	%rdx, %rdx
               	jne	<addr>
               	cmpl	$0x1, %edi
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %r8 # <addr>
               	cmpq	%r8, %rdx
               	setb	%r9b
               	movzbq	%r9b, %r9
               	subq	%r8, %rdx
               	subl	%r9d, %edi
               	cmpq	$-0x1, %rdx
               	jne	<addr>
               	testl	%edi, %edi
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	leaq	(%rcx,%rcx), %rdx
               	cmpq	%rcx, %rdx
               	setb	%dil
               	movzbq	%dil, %rdi
               	leaq	(%rsi,%rsi), %r8
               	addq	%r8, %rdi
               	movabsq	$0x22446688aaccee, %r11 # imm = 0x22446688AACCEE
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movabsq	$0x1133557799bbddfe, %r11 # imm = 0x1133557799BBDDFE
               	movq	%rdi, %rdx
               	cmpq	%r11, %rdi
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	testq	%rcx, %rcx
               	setne	%dil
               	movzbq	%dil, %rdi
               	movq	%rcx, %r8
               	negq	%r8
               	subq	%rsi, %rdx
               	subq	%rdi, %rdx
               	movabsq	$-0x11223344556677, %r11 # imm = 0xFFEEDDCCBBAA9989
               	movq	%r8, %r9
               	cmpq	%r11, %r8
               	jne	<addr>
               	movabsq	$0x7766554433221101, %r11 # imm = 0x7766554433221101
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	setne	%r9b
               	movzbq	%r9b, %r9
               	movq	%rdx, %r10
               	negq	%r10
               	negl	%r9d
               	movq	$-0x1, %rdx
               	cmpq	%rdx, %r10
               	jne	<addr>
               	cmpl	%edx, %r9d
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	movq	%rsi, %rdx
               	negq	%rdx
               	subq	%rdi, %rdx
               	movabsq	$-0x11223344556677, %r11 # imm = 0xFFEEDDCCBBAA9989
               	movq	%r8, %rdi
               	cmpq	%r11, %r8
               	jne	<addr>
               	movabsq	$0x7766554433221100, %r11 # imm = 0x7766554433221100
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	%rcx, %rdx
               	notq	%rdx
               	movq	%rsi, %rdi
               	notq	%rdi
               	movabsq	$-0x11223344556678, %r11 # imm = 0xFFEEDDCCBBAA9988
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movabsq	$0x7766554433221100, %r11 # imm = 0x7766554433221100
               	movq	%rdi, %rdx
               	cmpq	%r11, %rdi
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movq	%rcx, %rdx
               	andq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	movabsq	$0x11223344550000, %r11 # imm = 0x11223344550000
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movq	<rip>, %rdx # <addr>
               	shlq	$0x3f, %rdx
               	orq	%rsi, %rdx
               	movabsq	$-0x7766554433221101, %r11 # imm = 0x8899AABBCCDDEEFF
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movq	%rcx, %rdx
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	<rip>, %rdx # <addr>
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	<rip>, %rdx # <addr>
               	addq	%rcx, %rdx
               	cmpq	%rcx, %rdx
               	setb	%dil
               	movzbq	%dil, %rdi
               	addq	%rsi, %rdi
               	movabsq	$0x11223344556678, %r11 # imm = 0x11223344556678
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movabsq	$-0x7766554433221101, %r11 # imm = 0x8899AABBCCDDEEFF
               	movq	%rdi, %rdx
               	cmpq	%r11, %rdi
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %r8 # <addr>
               	cmpq	%r8, %rdx
               	jne	<addr>
               	cmpq	$0x1, %rdi
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	orq	%rax, %rcx
               	movabsq	$-0x77553310eeccaa8a, %rdx # imm = 0x88AACCEF11335576
               	addq	%rsi, %rcx
               	movabsq	$-0x77553310eeccaa8a, %r11 # imm = 0x88AACCEF11335576
               	movq	%rcx, %rsi
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	movq	<rip>, %rsi # <addr>
               	cmpq	%rsi, %rdx
               	setb	%dil
               	movzbq	%dil, %rdi
               	subq	%rsi, %rdx
               	subq	%rdi, %rcx
               	andq	$-0x100, %rdx
               	orq	$0x5, %rdx
               	movq	<rip>, %rsi # <addr>
               	shlq	$0x3f, %rsi
               	xorq	%rsi, %rcx
               	movabsq	$-0x77553310eeccaafb, %r11 # imm = 0x88AACCEF11335505
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movabsq	$0x8aaccef11335576, %r11 # imm = 0x8AACCEF11335576
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	retq
               	movl	$0xb, %eax
               	retq
               	movl	$0x8, %eax
               	retq
