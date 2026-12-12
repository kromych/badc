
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
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	leaq	(%rdi,%rdi,2), %r10
               	movq	%r10, 0x68(%rsp)
               	leaq	(%rsi,%rsi,4), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	(%rdi,%rsi), %r10
               	movq	%r10, 0x78(%rsp)
               	movq	%rdi, %r10
               	subq	%rsi, %r10
               	movq	%r10, 0x70(%rsp)
               	movq	%rdi, %r13
               	imulq	%rsi, %r13
               	leaq	0x7(%rdi), %r12
               	leaq	0x9(%rsi), %r15
               	imulq	$0xb, %rdi, %r14
               	imulq	$0xd, %rsi, %rbp
               	movq	%rdi, %r9
               	xorq	%rsi, %r9
               	movq	%rdi, %r8
               	orq	$0x40, %r8
               	movq	%rsi, %rdx
               	shlq	$0x3, %rdx
               	imulq	%rdi, %rdi
               	movq	%rsi, %r11
               	imulq	%rsi, %r11
               	leaq	<rip>, %rcx # <addr>
               	fldt	(%rcx)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm1
               	movq	0x60(%rsp), %rax
               	shlq	%rax
               	movq	0x68(%rsp), %r10
               	addq	%rax, %r10
               	movq	0x78(%rsp), %rax
               	leaq	(%rax,%rax,2), %rax
               	addq	%rax, %r10
               	movq	0x70(%rsp), %rax
               	shlq	$0x2, %rax
               	addq	%rax, %r10
               	leaq	(%r13,%r13,4), %rax
               	addq	%rax, %r10
               	imulq	$0x6, %r12, %rax
               	addq	%rax, %r10
               	imulq	$0x7, %r15, %rax
               	addq	%rax, %r10
               	movq	%r14, %rax
               	shlq	$0x3, %rax
               	addq	%rax, %r10
               	leaq	(%rbp,%rbp,8), %rax
               	addq	%rax, %r10
               	imulq	$0xa, %r9, %rax
               	addq	%rax, %r10
               	imulq	$0xb, %r8, %rax
               	addq	%rax, %r10
               	imulq	$0xc, %rdx, %rax
               	addq	%rax, %r10
               	imulq	$0xd, %rdi, %rax
               	addq	%rax, %r10
               	imulq	$0xe, %r11, %rax
               	leaq	(%r10,%rax), %rbx
               	vmulsd	<rip>, %xmm1, %xmm0
               	movsd	%xmm0, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	fstpt	0x10(%rcx)
               	subq	%rdi, %r11
               	leaq	(%r11,%rdx), %rax
               	subq	%r8, %rax
               	addq	%r9, %rax
               	subq	%rbp, %rax
               	leaq	(%rax,%r14), %rcx
               	movq	<rip>, %rax # <addr>
               	movsd	%xmm1, 0x58(%rsp)
               	movq	%r15, (%rsp)
               	movq	%rbx, 0x8(%rsp)
               	movq	%rcx, 0x10(%rsp)
               	movq	%rsi, 0x18(%rsp)
               	movq	%r13, %r8
               	movq	%r12, %r9
               	movq	0x68(%rsp), %rdi
               	movq	0x60(%rsp), %rsi
               	movq	0x78(%rsp), %rdx
               	movq	0x70(%rsp), %rcx
               	callq	*%rax
               	movsd	0x58(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rbx), %rcx
               	vmulsd	<rip>, %xmm1, %xmm0
               	cvttsd2si	%xmm0, %rax
               	leaq	(%rcx,%rax), %rsi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	fldt	0x20(%rdi)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm0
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
               	addq	$0x38, %rsp
               	retq

<main>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rdi,%rdi,2), %rdx
               	leaq	(%rsi,%rsi,4), %rax
               	movq	%rax, %rcx
               	shlq	%rcx
               	addq	%rdx, %rcx
               	leaq	(%rdi,%rsi), %r8
               	leaq	(%r8,%r8,2), %r9
               	addq	%rcx, %r9
               	movq	%rdi, %rcx
               	subq	%rsi, %rcx
               	movq	%rcx, %r10
               	shlq	$0x2, %r10
               	addq	%r9, %r10
               	movq	%rdi, %r9
               	imulq	%rsi, %r9
               	leaq	(%r9,%r9,4), %r11
               	addq	%r10, %r11
               	leaq	0x7(%rdi), %r10
               	imulq	$0x6, %r10, %rbx
               	addq	%r11, %rbx
               	leaq	0x9(%rsi), %r11
               	imulq	$0x7, %r11, %rbp
               	addq	%rbx, %rbp
               	shlq	%rax
               	addq	%rdx, %rax
               	leaq	(%r8,%r8,2), %rdx
               	addq	%rdx, %rax
               	shlq	$0x2, %rcx
               	addq	%rcx, %rax
               	leaq	(%r9,%r9,4), %rcx
               	addq	%rcx, %rax
               	imulq	$0x6, %r10, %rcx
               	addq	%rcx, %rax
               	imulq	$0x7, %r11, %rcx
               	addq	%rcx, %rax
               	imulq	$0xb, %rdi, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdx, %rax
               	imulq	$0xd, %rsi, %rdx
               	leaq	(%rdx,%rdx,8), %r8
               	addq	%r8, %rax
               	movq	%rdi, %r8
               	xorq	%rsi, %r8
               	imulq	$0xa, %r8, %r9
               	addq	%r9, %rax
               	movq	%rdi, %r9
               	orq	$0x40, %r9
               	imulq	$0xb, %r9, %r10
               	addq	%r10, %rax
               	movq	%rsi, %r10
               	shlq	$0x3, %r10
               	imulq	$0xc, %r10, %r11
               	addq	%r11, %rax
               	movq	%rdi, %r11
               	imulq	%rdi, %r11
               	imulq	$0xd, %r11, %rbx
               	addq	%rax, %rbx
               	movq	%rsi, %rax
               	imulq	%rsi, %rax
               	imulq	$0xe, %rax, %r14
               	addq	%r14, %rbx
               	movq	%rbx, %r14
               	shlq	$0x3, %r14
               	addq	%r14, %rbp
               	subq	%r11, %rax
               	addq	%r10, %rax
               	subq	%r9, %rax
               	addq	%r8, %rax
               	subq	%rdx, %rax
               	addq	%rcx, %rax
               	leaq	(%rax,%rax,8), %rax
               	addq	%rbp, %rax
               	imulq	$0xa, %rsi, %rcx
               	addq	%rcx, %rax
               	addq	%rbx, %rax
               	leaq	0x7(%rax), %rbx
               	callq	<addr>
               	cmpq	%rbx, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	leaq	<rip>, %rax # <addr>
               	fldt	0x10(%rax)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
