
long_double_outgoing_area_borrow.x64:	file format elf64-x86-64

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

<weigh10>:
               	shlq	%rsi
               	leaq	(%rdi,%rsi), %rax
               	leaq	(%rdx,%rdx,2), %rdx
               	addq	%rdx, %rax
               	shlq	$0x2, %rcx
               	addq	%rcx, %rax
               	leaq	(%r8,%r8,4), %rcx
               	addq	%rcx, %rax
               	imulq	$0x6, %r9, %rcx
               	addq	%rcx, %rax
               	imulq	$0x7, 0x8(%rsp), %rcx
               	addq	%rax, %rcx
               	movq	0x10(%rsp), %rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	movq	0x18(%rsp), %rcx
               	leaq	(%rcx,%rcx,8), %rcx
               	addq	%rcx, %rax
               	imulq	$0xa, 0x20(%rsp), %rcx
               	addq	%rcx, %rax
               	retq

<mix>:
               	subq	$0x78, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rsi, %rbx
               	leaq	(%rdi,%rdi,2), %r10
               	movq	%r10, 0x70(%rsp)
               	leaq	(%rbx,%rbx,4), %r10
               	movq	%r10, 0x68(%rsp)
               	leaq	(%rdi,%rbx), %r10
               	movq	%r10, 0x80(%rsp)
               	movq	%rdi, %r10
               	subq	%rbx, %r10
               	movq	%r10, 0x78(%rsp)
               	movq	%rdi, %r10
               	imulq	%rbx, %r10
               	movq	%r10, 0x98(%rsp)
               	leaq	0x7(%rdi), %r10
               	movq	%r10, 0x90(%rsp)
               	leaq	0x9(%rbx), %r10
               	movq	%r10, 0x88(%rsp)
               	imulq	$0xb, %rdi, %r10
               	movq	%r10, 0xa8(%rsp)
               	imulq	$0xd, %rbx, %r10
               	movq	%r10, 0xb0(%rsp)
               	movq	%rdi, %r10
               	xorq	%rbx, %r10
               	movq	%r10, 0xb8(%rsp)
               	movq	%rdi, %r12
               	orq	$0x40, %r12
               	movq	%rbx, %r13
               	shlq	$0x3, %r13
               	movq	%rdi, %r14
               	imulq	%rdi, %r14
               	movq	%rbx, %r15
               	imulq	%rbx, %r15
               	leaq	<rip>, %r9 # <addr>
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movapd	%xmm0, %xmm1
               	movq	0x68(%rsp), %rax
               	shlq	%rax
               	movq	0x70(%rsp), %rcx
               	addq	%rax, %rcx
               	movq	0x80(%rsp), %rax
               	leaq	(%rax,%rax,2), %rax
               	addq	%rax, %rcx
               	movq	0x78(%rsp), %rax
               	shlq	$0x2, %rax
               	addq	%rax, %rcx
               	movq	0x98(%rsp), %rax
               	leaq	(%rax,%rax,4), %rax
               	addq	%rax, %rcx
               	movq	0x90(%rsp), %rax
               	imulq	$0x6, %rax, %rax
               	addq	%rax, %rcx
               	movq	0x88(%rsp), %rax
               	imulq	$0x7, %rax, %rax
               	addq	%rax, %rcx
               	movq	0xa8(%rsp), %rax
               	shlq	$0x3, %rax
               	addq	%rax, %rcx
               	movq	0xb0(%rsp), %rax
               	leaq	(%rax,%rax,8), %rax
               	addq	%rax, %rcx
               	movq	0xb8(%rsp), %rax
               	imulq	$0xa, %rax, %rax
               	addq	%rax, %rcx
               	imulq	$0xb, %r12, %rax
               	addq	%rax, %rcx
               	imulq	$0xc, %r13, %rax
               	addq	%rax, %rcx
               	imulq	$0xd, %r14, %rax
               	addq	%rax, %rcx
               	imulq	$0xe, %r15, %rax
               	leaq	(%rcx,%rax), %rbp
               	vmulsd	<rip>, %xmm1, %xmm0
               	movsd	%xmm1, 0xa0(%rsp)
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x50(%rsp)
               	movq	0x50(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x58(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movq	%r15, %rax
               	subq	%r14, %rax
               	addq	%r13, %rax
               	subq	%r12, %rax
               	addq	0xb8(%rsp), %rax
               	subq	0xb0(%rsp), %rax
               	movq	%rax, %rcx
               	addq	0xa8(%rsp), %rcx
               	movq	<rip>, %rax # <addr>
               	movq	0x88(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rbp, 0x8(%rsp)
               	movq	%rcx, 0x10(%rsp)
               	movq	%rbx, 0x18(%rsp)
               	movq	0x70(%rsp), %rdi
               	movq	0x68(%rsp), %rsi
               	movq	0x80(%rsp), %rdx
               	movq	0x78(%rsp), %rcx
               	movq	0x98(%rsp), %r8
               	movq	0x90(%rsp), %r9
               	callq	*%rax
               	movq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	leaq	0x20(%rax), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	leaq	(%rbx,%rbp), %rcx
               	movsd	0xa0(%rsp), %xmm14
               	vmulsd	<rip>, %xmm14, %xmm1
               	cvttsd2si	%xmm1, %rax
               	leaq	(%rcx,%rax), %rsi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	comisd	<rip>, %xmm0
               	cmovaq	%rdx, %rcx
               	leaq	(%rsi,%rcx), %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x78, %rsp
               	retq

<main>:
               	subq	$0x20, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rsi,%rsi,4), %rax
               	shlq	%rax
               	leaq	(%rdi,%rdi,2), %rcx
               	addq	%rcx, %rax
               	leaq	(%rdi,%rsi), %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	addq	%rax, %rcx
               	movq	%rdi, %rax
               	subq	%rsi, %rax
               	shlq	$0x2, %rax
               	addq	%rcx, %rax
               	movq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	addq	%rcx, %rax
               	leaq	0x7(%rdi), %rcx
               	imulq	$0x6, %rcx, %rcx
               	addq	%rcx, %rax
               	leaq	0x9(%rsi), %rcx
               	imulq	$0x7, %rcx, %rcx
               	addq	%rax, %rcx
               	imulq	$0xb, %rdi, %rdx
               	movq	%rdx, %rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	imulq	$0xd, %rsi, %r8
               	leaq	(%r8,%r8,8), %r9
               	addq	%r9, %rax
               	movq	%rdi, %r9
               	xorq	%rsi, %r9
               	imulq	$0xa, %r9, %r10
               	addq	%r10, %rax
               	movq	%rdi, %r10
               	orq	$0x40, %r10
               	imulq	$0xb, %r10, %r11
               	addq	%r11, %rax
               	movq	%rsi, %r11
               	shlq	$0x3, %r11
               	imulq	$0xc, %r11, %rbx
               	addq	%rbx, %rax
               	movq	%rdi, %rbx
               	imulq	%rdi, %rbx
               	imulq	$0xd, %rbx, %rbp
               	addq	%rax, %rbp
               	movq	%rsi, %rax
               	imulq	%rsi, %rax
               	imulq	$0xe, %rax, %r14
               	addq	%r14, %rbp
               	movq	%rbp, %r14
               	shlq	$0x3, %r14
               	addq	%r14, %rcx
               	subq	%rbx, %rax
               	addq	%r11, %rax
               	subq	%r10, %rax
               	addq	%r9, %rax
               	subq	%r8, %rax
               	addq	%rdx, %rax
               	leaq	(%rax,%rax,8), %rax
               	addq	%rcx, %rax
               	imulq	$0xa, %rsi, %rcx
               	addq	%rcx, %rax
               	addq	%rbp, %rax
               	leaq	0x7(%rax), %rbx
               	callq	<addr>
               	cmpq	%rbx, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x20, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %r9
               	leaq	0x40(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0x40(%rsp)
               	movq	$0x4000, 0x48(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x20, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x20, %rsp
               	retq
