
functions_that_return_what_a_call_does.x64:	file format elf64-x86-64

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

<pair_of>:
               	movq	%rdi, %rax
               	movq	%rsi, %rdx
               	retq

<mixed_of>:
               	movl	%edi, %eax
               	retq

<quad_of>:
               	movq	%rdi, %rax
               	vaddsd	<rip>, %xmm0, %xmm1
               	vaddsd	<rip>, %xmm0, %xmm2
               	vaddsd	<rip>, %xmm0, %xmm3
               	movsd	%xmm0, (%rax)
               	movsd	%xmm1, 0x8(%rax)
               	movsd	%xmm2, 0x10(%rax)
               	movsd	%xmm3, 0x18(%rax)
               	retq

<big_of>:
               	movq	%rdi, %rax
               	movq	$0x1, (%rax)
               	leaq	0x1(%rsi), %rcx
               	movq	%rcx, 0x8(%rax)
               	movq	%rsi, %rcx
               	shlq	%rcx
               	incq	%rcx
               	movq	%rcx, 0x10(%rax)
               	leaq	(%rsi,%rsi,2), %rcx
               	incq	%rcx
               	movq	%rcx, 0x18(%rax)
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	incq	%rcx
               	movq	%rcx, 0x20(%rax)
               	leaq	(%rsi,%rsi,4), %rcx
               	incq	%rcx
               	movq	%rcx, 0x28(%rax)
               	imulq	$0x6, %rsi, %rcx
               	incq	%rcx
               	movq	%rcx, 0x30(%rax)
               	imulq	$0x7, %rsi, %rcx
               	incq	%rcx
               	movq	%rcx, 0x38(%rax)
               	shlq	$0x3, %rsi
               	leaq	0x1(%rsi), %rcx
               	movq	%rcx, 0x40(%rax)
               	retq

<turned>:
               	subq	$0x58, %rsp
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x80(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x88(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x90(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0x98(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	movq	0xa0(%rsp), %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rdi, %rax
               	movq	0x48(%rsp), %rcx
               	movq	%rcx, (%rax)
               	movq	0x40(%rsp), %rcx
               	movq	%rcx, 0x8(%rax)
               	movq	0x38(%rsp), %rcx
               	movq	%rcx, 0x10(%rax)
               	movq	0x30(%rsp), %rcx
               	movq	%rcx, 0x18(%rax)
               	movq	0x28(%rsp), %rcx
               	movq	%rcx, 0x20(%rax)
               	movq	0x20(%rsp), %rcx
               	movq	%rcx, 0x28(%rax)
               	movq	0x18(%rsp), %rcx
               	movq	%rcx, 0x30(%rax)
               	movq	0x10(%rsp), %rcx
               	movq	%rcx, 0x38(%rax)
               	movq	0x8(%rsp), %rcx
               	movq	%rcx, 0x40(%rax)
               	addq	$0x58, %rsp
               	retq

<main>:
               	subq	$0x108, %rsp            # imm = 0x108
               	subq	$0x50, %rsp
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x4, %rax
               	jne	<addr>
               	cmpq	$0x3, %rdx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	movq	%rdx, %rdi
               	movq	%rax, %rsi
               	callq	<addr>
               	cmpq	$0x3, %rax
               	jne	<addr>
               	cmpq	$0x4, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	movl	$0x2, 0x70(%rsp)
               	movsd	<rip>, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	movl	%eax, 0x70(%rsp)
               	vmulsd	<rip>, %xmm0, %xmm0
               	leal	0x1(%rax), %edi
               	callq	<addr>
               	movl	%eax, 0x70(%rsp)
               	vmulsd	<rip>, %xmm0, %xmm0
               	leal	0x1(%rax), %edi
               	callq	<addr>
               	movl	%eax, 0x70(%rsp)
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	movsd	<rip>, %xmm0
               	leaq	0x130(%rsp), %rdi
               	callq	<addr>
               	movsd	0x130(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x138(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x140(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x148(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	leaq	0x78(%rsp), %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	leaq	0x78(%rsp), %rax
               	cmpq	$0x1, 0x78(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	cmpq	$0x8, 0x80(%rsp)
               	jne	<addr>
               	cmpq	$0xf, 0x88(%rsp)
               	jne	<addr>
               	cmpq	$0x16, 0x90(%rsp)
               	jne	<addr>
               	cmpq	$0x1d, 0x98(%rsp)
               	jne	<addr>
               	cmpq	$0x24, 0xa0(%rsp)
               	jne	<addr>
               	cmpq	$0x2b, 0xa8(%rsp)
               	jne	<addr>
               	cmpq	$0x32, 0xb0(%rsp)
               	jne	<addr>
               	cmpq	$0x39, 0xb8(%rsp)
               	jne	<addr>
               	leaq	0xc0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r9)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%r9)
               	movq	0x40(%rax), %r10
               	movq	%r10, 0x40(%r9)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	leaq	0x108(%rsp), %rdi
               	callq	<addr>
               	movq	0x108(%rsp), %rax
               	movq	0x110(%rsp), %rcx
               	movq	0x118(%rsp), %rdx
               	movq	0x120(%rsp), %rsi
               	movq	0x128(%rsp), %rdi
               	movq	0x130(%rsp), %r8
               	movq	0x138(%rsp), %r9
               	movq	0x140(%rsp), %r10
               	movq	0x148(%rsp), %r11
               	movq	%rax, 0x78(%rsp)
               	movq	%rcx, 0x80(%rsp)
               	movq	%rdx, 0x88(%rsp)
               	movq	%rsi, 0x90(%rsp)
               	movq	%rdi, 0x98(%rsp)
               	movq	%r8, 0xa0(%rsp)
               	movq	%r9, 0xa8(%rsp)
               	movq	%r10, 0xb0(%rsp)
               	movq	%r11, 0xb8(%rsp)
               	movq	%r10, 0x60(%rsp)
               	leaq	0x78(%rsp), %r10
               	movq	%r10, 0x68(%rsp)
               	cmpq	$0x39, %rax
               	movq	0x60(%rsp), %r10
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	cmpq	$0x32, %rcx
               	jne	<addr>
               	cmpq	$0x2b, %rdx
               	jne	<addr>
               	cmpq	$0x24, %rsi
               	jne	<addr>
               	cmpq	$0x1d, %rdi
               	jne	<addr>
               	cmpq	$0x16, %r8
               	jne	<addr>
               	cmpq	$0xf, %r9
               	jne	<addr>
               	cmpq	$0x8, %r10
               	jne	<addr>
               	cmpq	$0x1, %r11
               	jne	<addr>
               	leaq	0x108(%rsp), %rdi
               	movq	0x68(%rsp), %r10
               	movups	(%r10), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%r10), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movups	0x20(%r10), %xmm14
               	movups	%xmm14, 0x20(%rdi)
               	movups	0x30(%r10), %xmm14
               	movups	%xmm14, 0x30(%rdi)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x40(%rdi)
               	leaq	0xc0(%rsp), %r9
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rdi), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	movups	0x20(%rdi), %xmm14
               	movups	%xmm14, 0x20(%r9)
               	movups	0x30(%rdi), %xmm14
               	movups	%xmm14, 0x30(%r9)
               	movq	0x40(%rdi), %r10
               	movq	%r10, 0x40(%r9)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	callq	<addr>
               	movq	0x108(%rsp), %rax
               	movq	0x110(%rsp), %rcx
               	movq	0x118(%rsp), %rdx
               	movq	0x120(%rsp), %rsi
               	movq	0x128(%rsp), %rdi
               	movq	0x130(%rsp), %r8
               	movq	0x138(%rsp), %r9
               	movq	0x140(%rsp), %r10
               	movq	0x148(%rsp), %r11
               	movq	%rax, 0xc0(%rsp)
               	movq	%rcx, 0xc8(%rsp)
               	movq	%rdx, 0xd0(%rsp)
               	movq	%rsi, 0xd8(%rsp)
               	movq	%rdi, 0xe0(%rsp)
               	movq	%r8, 0xe8(%rsp)
               	movq	%r9, 0xf0(%rsp)
               	movq	%r10, 0xf8(%rsp)
               	movq	%r11, 0x100(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	leaq	0x108(%rsp), %rdi
               	callq	<addr>
               	movq	0x108(%rsp), %rax
               	movq	0x110(%rsp), %rdx
               	movq	0x118(%rsp), %rsi
               	movq	0x120(%rsp), %rdi
               	movq	0x128(%rsp), %r8
               	movq	0x130(%rsp), %r9
               	movq	0x138(%rsp), %r10
               	movq	0x140(%rsp), %r11
               	movq	0x148(%rsp), %rcx
               	movq	%rax, 0x78(%rsp)
               	movq	%rdx, 0x80(%rsp)
               	movq	%rsi, 0x88(%rsp)
               	movq	%rdi, 0x90(%rsp)
               	movq	%r8, 0x98(%rsp)
               	movq	%r9, 0xa0(%rsp)
               	movq	%r10, 0xa8(%rsp)
               	movq	%r11, 0xb0(%rsp)
               	movq	%rcx, 0xb8(%rsp)
               	leaq	0x78(%rsp), %rdx
               	cmpq	$0x39, %rax
               	jne	<addr>
               	cmpq	$0x1, %rcx
               	jne	<addr>
               	leaq	0xc0(%rsp), %r9
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rdx), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	movups	0x20(%rdx), %xmm14
               	movups	%xmm14, 0x20(%r9)
               	movups	0x30(%rdx), %xmm14
               	movups	%xmm14, 0x30(%r9)
               	movq	0x40(%rdx), %r10
               	movq	%r10, 0x40(%r9)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	leaq	0x108(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x1, 0x108(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	movl	$0x8, %edi
               	movl	$0x9, %esi
               	callq	<addr>
               	cmpq	$0x8, %rax
               	jne	<addr>
               	cmpq	$0x9, %rdx
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%eax, %eax
               	addq	$0x50, %rsp
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
