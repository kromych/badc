
long_double_computes_in_its_format.x64:	file format elf64-x86-64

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

<sum>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xf8, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	pushq	%rbx
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xd0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%edi, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0xe0(%rbp)
               	movq	-0xe0(%rbp), %rax
               	movq	%rax, -0xf0(%rbp)
               	movq	-0xd8(%rbp), %rax
               	movq	%rax, -0xe8(%rbp)
               	xorl	%ebx, %ebx
               	cmpl	-0xd0(%rbp), %ebx
               	jge	<addr>
               	leaq	-0xf0(%rbp), %r9
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movq	0x8(%r11), %r10
               	addq	$0xf, %r10
               	andq	$-0x10, %r10
               	movq	%r10, 0x8(%r11)
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rax
               	subq	$0x20, %rsp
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0xe0(%rbp)
               	movq	-0xe0(%rbp), %rax
               	movq	%rax, -0xf0(%rbp)
               	movq	-0xd8(%rbp), %rax
               	movq	%rax, -0xe8(%rbp)
               	incl	%ebx
               	cmpl	-0xd0(%rbp), %ebx
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xf0(%rbp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	popq	%rbx
               	leave
               	retq

<id>:
               	subq	$0x18, %rsp
               	movq	0x20(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x28(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0xb8, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	movq	0x80(%rsp), %rax
               	movq	%rax, 0x30(%rsp)
               	movq	0x88(%rsp), %rax
               	movq	%rax, 0x38(%rsp)
               	movl	$0x1, %ebx
               	leaq	0x30(%rsp), %rbp
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	movq	%rbp, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	movq	0x80(%rsp), %rax
               	movq	%rax, 0x30(%rsp)
               	movq	0x88(%rsp), %rax
               	movq	%rax, 0x38(%rsp)
               	incl	%ebx
               	cmpl	$0x40, %ebx
               	jl	<addr>
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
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
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x40(%rsp)
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	addq	$0xb8, %rsp
               	retq
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	leaq	0x80(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x80(%rsp)
               	movq	$0x3fc0, 0x88(%rsp)     # imm = 0x3FC0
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x60(%rsp)
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x3fc0, 0x48(%rsp)     # imm = 0x3FC0
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movabsq	$-0x3333333333333333, %rax # imm = 0xCCCCCCCCCCCCCCCD
               	movq	%rax, 0x50(%rsp)
               	movq	$0x3ffb, 0x58(%rsp)     # imm = 0x3FFB
               	movsd	<rip>, %xmm0 # <addr>
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	setne	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	movq	0x80(%rsp), %rax
               	movq	%rax, 0x40(%rsp)
               	movq	0x88(%rsp), %rax
               	movq	%rax, 0x48(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x50(%rsp), %r9
               	movq	0x80(%rsp), %rax
               	movq	%rax, 0x50(%rsp)
               	movq	0x88(%rsp), %rax
               	movq	%rax, 0x58(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	xorps	%xmm0, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x40(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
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
               	jne	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	leaq	0x30(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x50(%rsp)
               	movq	$0x3fff, 0x58(%rsp)     # imm = 0x3FFF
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
               	movl	$0x2, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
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
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x30(%rsp), %rax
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
               	jne	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movabsq	$-0x7fffffffffffffff, %rdi # imm = 0x8000000000000001
               	pushq	%rdi
               	fildll	(%rsp)
               	testq	%rdi, %rdi
               	jns	<addr>
               	movl	$0x5f800000, (%rsp)     # imm = 0x5F800000
               	fadds	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	movl	$0x5f000000, 0x8(%rsp)  # imm = 0x5F000000
               	flds	0x8(%rsp)
               	fucompi	%st(1), %st
               	movl	$0x0, %ecx
               	ja	<addr>
               	fsubs	0x8(%rsp)
               	movl	$0x1, %ecx
               	fnstcw	(%rsp)
               	movzwl	(%rsp), %eax
               	orl	$0xc00, %eax            # imm = 0xC00
               	movw	%ax, 0x2(%rsp)
               	fldcw	0x2(%rsp)
               	fistpll	0x8(%rsp)
               	fldcw	(%rsp)
               	movq	0x8(%rsp), %rax
               	shlq	$0x3f, %rcx
               	xorq	%rcx, %rax
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	cmpq	%rcx, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x60(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x68(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	movq	0x80(%rsp), %rax
               	movq	%rax, 0x60(%rsp)
               	movq	0x88(%rsp), %rcx
               	movq	%rcx, 0x68(%rsp)
               	leaq	0x40(%rsp), %r9
               	movq	%rax, 0x40(%rsp)
               	movq	%rcx, 0x48(%rsp)
               	leaq	0x50(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x50(%rsp)
               	movq	$0x3fff, 0x58(%rsp)     # imm = 0x3FFF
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	movq	0x80(%rsp), %rax
               	movq	%rax, 0x60(%rsp)
               	movq	0x88(%rsp), %rax
               	movq	%rax, 0x68(%rsp)
               	leaq	0x60(%rsp), %r9
               	leaq	0x30(%rsp), %rax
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
               	fsub	%st(1), %st
               	fstp	%st(1)
               	fstpt	0x50(%rsp)
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	movl	$0x9, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	leaq	0x70(%rsp), %r10
               	movq	%r10, 0xa8(%rsp)
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x70(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x78(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r10
               	movq	%r10, 0xa0(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x78(%rsp), %rcx
               	leaq	0xb0(%rsp), %rbx
               	movq	%rax, 0xb0(%rsp)
               	movq	%rcx, 0xb8(%rsp)
               	leaq	0x90(%rsp), %rbp
               	movq	%rbx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0xa0(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %rax
               	movups	(%rbx), %xmm14
               	movups	%xmm14, (%rbp)
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rbp)
               	movq	%rbx, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rbp, %r10
               	movq	0xa8(%rsp), %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x48(%rsp), %rbx
               	movq	%r10, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x70(%rsp), %rax
               	leaq	0xc0(%rsp), %r9
               	movq	$0x0, 0xc0(%rsp)
               	movq	$0x0, 0xc8(%rsp)
               	leaq	0xd0(%rsp), %rcx
               	movq	$0x0, 0xd0(%rsp)
               	movq	$0x0, 0xd8(%rsp)
               	movq	%r9, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rcx, %r10
               	movq	%rax, %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x48(%rsp), %rbx
               	leaq	0x30(%rsp), %rax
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
               	jne	<addr>
               	movl	$0xa, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movq	$-0x1, 0x50(%rsp)
               	movq	$0x7ffe, 0x58(%rsp)     # imm = 0x7FFE
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x60(%rsp)
               	movq	$-0x1, 0x40(%rsp)
               	movq	$0x7ffe, 0x48(%rsp)     # imm = 0x7FFE
               	movl	$0x4, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	jne	<addr>
               	movq	$-0x1, 0x60(%rsp)
               	movq	$0x7ffe, 0x68(%rsp)     # imm = 0x7FFE
               	movq	$-0x1, 0x40(%rsp)
               	movq	$0x7ffe, 0x48(%rsp)     # imm = 0x7FFE
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x60(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	jne	<addr>
               	movl	$0xb, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x1, 0x48(%rsp)
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	fstpt	0x50(%rsp)
               	xorl	%edi, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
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
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x1, 0x48(%rsp)
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x80(%rsp)
               	leaq	0x80(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x80(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x80(%rsp)
               	movq	$0x1, 0x88(%rsp)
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
               	fcompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jl	<addr>
               	movl	$0xc, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0xb8, %rsp
               	retq
