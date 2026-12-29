
zero_fill_auto_var_init.x64:	file format elf64-x86-64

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

<uninit_64>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movq	%rdi, %rcx
               	andq	$0x7, %rcx
               	movq	%rdi, (%rsp,%rcx,8)
               	movq	(%rsp), %rax
               	addq	0x38(%rsp), %rax
               	addq	$0x48, %rsp
               	retq

<uninit_256>:
               	subq	$0x108, %rsp            # imm = 0x108
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movups	%xmm14, 0x60(%rax)
               	movups	%xmm14, 0x70(%rax)
               	movups	%xmm14, 0x80(%rax)
               	movups	%xmm14, 0x90(%rax)
               	movups	%xmm14, 0xa0(%rax)
               	movups	%xmm14, 0xb0(%rax)
               	movups	%xmm14, 0xc0(%rax)
               	movups	%xmm14, 0xd0(%rax)
               	movups	%xmm14, 0xe0(%rax)
               	movups	%xmm14, 0xf0(%rax)
               	movq	%rdi, %rcx
               	andq	$0x1f, %rcx
               	movq	%rdi, (%rsp,%rcx,8)
               	movq	(%rsp), %rax
               	addq	0xf8(%rsp), %rax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq

<uninit_264>:
               	subq	$0x118, %rsp            # imm = 0x118
               	leaq	0x8(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	movups	%xmm14, 0x30(%rcx)
               	movups	%xmm14, 0x40(%rcx)
               	movups	%xmm14, 0x50(%rcx)
               	movups	%xmm14, 0x60(%rcx)
               	movups	%xmm14, 0x70(%rcx)
               	movups	%xmm14, 0x80(%rcx)
               	movups	%xmm14, 0x90(%rcx)
               	movups	%xmm14, 0xa0(%rcx)
               	movups	%xmm14, 0xb0(%rcx)
               	movups	%xmm14, 0xc0(%rcx)
               	movups	%xmm14, 0xd0(%rcx)
               	movups	%xmm14, 0xe0(%rcx)
               	movups	%xmm14, 0xf0(%rcx)
               	movq	$0x0, 0x100(%rcx)
               	movabsq	$0xf83e0f83e0f83e1, %rsi # imm = 0xF83E0F83E0F83E1
               	movq	%rdi, %rax
               	mulq	%rsi
               	shrq	%rdx
               	imulq	$0x21, %rdx, %rax
               	movq	%rdi, %rdx
               	subq	%rax, %rdx
               	movq	%rdi, 0x8(%rsp,%rdx,8)
               	movq	0x8(%rsp), %rax
               	addq	0x108(%rsp), %rax
               	addq	$0x118, %rsp            # imm = 0x118
               	retq

<uninit_4k>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	leaq	-0x1000(%rbp), %rax
               	xorps	%xmm14, %xmm14
               	movq	%rax, %r10
               	leaq	0x1000(%r10), %r11
               	movups	%xmm14, (%r10)
               	addq	$0x10, %r10
               	cmpq	%r11, %r10
               	jb	<addr>
               	movq	%rdi, %rcx
               	andq	$0x1ff, %rcx            # imm = 0x1FF
               	movq	%rdi, -0x1000(%rbp,%rcx,8)
               	movq	-0x1000(%rbp), %rax
               	addq	-0x8(%rbp), %rax
               	leave
               	retq

<uninit_64k>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movl	$0x10, %r11d
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	leaq	-0x10000(%rbp), %rax
               	xorps	%xmm14, %xmm14
               	movq	%rax, %r10
               	leaq	0x10000(%r10), %r11
               	movups	%xmm14, (%r10)
               	addq	$0x10, %r10
               	cmpq	%r11, %r10
               	jb	<addr>
               	movq	%rdi, %rcx
               	andq	$0x1fff, %rcx           # imm = 0x1FFF
               	movq	%rdi, -0x10000(%rbp,%rcx,8)
               	movq	-0x10000(%rbp), %rax
               	addq	-0x8(%rbp), %rax
               	leave
               	retq

<uninit_vla>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	movq	%rdi, %rax
               	shlq	$0x3, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r8
               	subq	%r11, %r8
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r8, %rsp
               	addq	$0x7, %rax
               	andq	$-0x8, %rax
               	leaq	(%r8,%rax), %rdx
               	xorl	%eax, %eax
               	movq	%rdx, %rcx
               	subq	%r8, %rcx
               	xorl	%r9d, %r9d
               	cmpq	%rdx, %r8
               	cmovaq	%r9, %rcx
               	shrq	$0x3, %rcx
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%r8,%rcx), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%r8, %rcx
               	cmpq	%rdx, %rcx
               	jae	<addr>
               	movq	$0x0, %cs:(%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%r8, %rcx
               	cmpq	%rdx, %rcx
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	movq	%rsi, (%r8,%rdx,8)
               	movq	(%r8), %rax
               	addq	-0x8(%r8,%rdi,8), %rax
               	leave
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
