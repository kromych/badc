
long_double_parameter_shapes.x64:	file format elf64-x86-64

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

<ident>:
               	subq	$0x18, %rsp
               	subq	$0x10, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	leaq	0x10(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	addq	$0x18, %rsp
               	retq

<twice>:
               	subq	$0x28, %rsp
               	subq	$0x20, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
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
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq

<magnitude>:
               	subq	$0x38, %rsp
               	subq	$0x20, %rsp
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	xorl	%edi, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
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
               	fcompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jge	<addr>
               	leaq	0x40(%rsp), %rax
               	movq	0x20(%rsp), %rcx
               	movq	%rcx, 0x40(%rsp)
               	movq	0x28(%rsp), %rcx
               	xorq	$0x8000, %rcx           # imm = 0x8000
               	movq	%rcx, 0x48(%rsp)
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>

<ninth>:
               	subq	$0x58, %rsp
               	subq	$0x10, %rsp
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movsd	%xmm0, 0x58(%rsp)
               	movsd	%xmm1, 0x50(%rsp)
               	movsd	%xmm2, 0x48(%rsp)
               	movsd	%xmm3, 0x40(%rsp)
               	movsd	%xmm4, 0x38(%rsp)
               	movsd	%xmm5, 0x30(%rsp)
               	movsd	%xmm6, 0x28(%rsp)
               	movsd	%xmm7, 0x20(%rsp)
               	leaq	0x10(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	vaddsd	0x58(%rsp), %xmm0, %xmm0
               	vaddsd	0x50(%rsp), %xmm0, %xmm0
               	vaddsd	0x48(%rsp), %xmm0, %xmm0
               	vaddsd	0x40(%rsp), %xmm0, %xmm0
               	vaddsd	0x38(%rsp), %xmm0, %xmm0
               	vaddsd	0x30(%rsp), %xmm0, %xmm0
               	vaddsd	0x28(%rsp), %xmm0, %xmm0
               	vaddsd	0x20(%rsp), %xmm0, %xmm0
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq

<mixed>:
               	subq	$0x38, %rsp
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movsd	%xmm0, 0x38(%rsp)
               	leaq	0x10(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	vaddsd	0x38(%rsp), %xmm0, %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movsd	0x38(%rsp), %xmm14
               	vaddsd	%xmm0, %xmm14, %xmm0
               	addq	$0x10, %rsp
               	addq	$0x38, %rsp
               	retq

<through_address>:
               	subq	$0x18, %rsp
               	subq	$0x10, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	leaq	0x10(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	addq	$0x18, %rsp
               	retq

<vsum>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xe8, %rsp
               	movq	%rdi, -0xe0(%rbp)
               	movq	%rsi, -0xd8(%rbp)
               	movq	%rdx, -0xd0(%rbp)
               	movq	%rcx, -0xc8(%rbp)
               	movq	%r8, -0xc0(%rbp)
               	movq	%r9, -0xb8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xb0(%rbp)
               	movups	%xmm1, -0xa0(%rbp)
               	movups	%xmm2, -0x90(%rbp)
               	movups	%xmm3, -0x80(%rbp)
               	movups	%xmm4, -0x70(%rbp)
               	movups	%xmm5, -0x60(%rbp)
               	movups	%xmm6, -0x50(%rbp)
               	movups	%xmm7, -0x40(%rbp)
               	pushq	%rbx
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xe0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xe0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%ebx, %ebx
               	xorps	%xmm1, %xmm1
               	cmpl	-0xe0(%rbp), %ebx
               	jge	<addr>
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movq	0x8(%r11), %r10
               	addq	$0xf, %r10
               	andq	$-0x10, %r10
               	movq	%r10, 0x8(%r11)
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %r9
               	movsd	%xmm1, 0xc8(%rsp)
               	subq	$0x10, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	movsd	0xc8(%rsp), %xmm1
               	addsd	%xmm0, %xmm1
               	incl	%ebx
               	nopl	(%rax,%rax)
               	cmpl	-0xe0(%rbp), %ebx
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	movapd	%xmm1, %xmm0
               	popq	%rbx
               	leave
               	retq

<vmixed>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x108, %rsp            # imm = 0x108
               	movq	%rdi, -0xe0(%rbp)
               	movq	%rsi, -0xd8(%rbp)
               	movq	%rdx, -0xd0(%rbp)
               	movq	%rcx, -0xc8(%rbp)
               	movq	%r8, -0xc0(%rbp)
               	movq	%r9, -0xb8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xb0(%rbp)
               	movups	%xmm1, -0xa0(%rbp)
               	movups	%xmm2, -0x90(%rbp)
               	movups	%xmm3, -0x80(%rbp)
               	movups	%xmm4, -0x70(%rbp)
               	movups	%xmm5, -0x60(%rbp)
               	movups	%xmm6, -0x50(%rbp)
               	movups	%xmm7, -0x40(%rbp)
               	pushq	%rbx
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xe0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xe0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movl	0x4(%r11), %r10d
               	cmpq	$0xb0, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x10, 0x4(%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rax
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0xe8(%rsp)
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movq	0x8(%r11), %r10
               	addq	$0xf, %r10
               	andq	$-0x10, %r10
               	movq	%r10, 0x8(%r11)
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rax
               	movq	(%rax), %rcx
               	movq	%rcx, -0x100(%rbp)
               	movq	0x8(%rax), %rax
               	movq	%rax, -0xf8(%rbp)
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rax
               	movslq	(%rax), %rbx
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movq	0x8(%r11), %r10
               	addq	$0xf, %r10
               	andq	$-0x10, %r10
               	movq	%r10, 0x8(%r11)
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rax
               	movq	(%rax), %rcx
               	movq	%rcx, -0xf0(%rbp)
               	movq	0x8(%rax), %rax
               	movq	%rax, -0xe8(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x100(%rbp), %r9
               	subq	$0x10, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	movsd	0xe8(%rsp), %xmm14
               	vaddsd	%xmm0, %xmm14, %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rbx, %xmm1
               	vaddsd	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0xe8(%rsp)
               	leaq	-0xf0(%rbp), %r9
               	subq	$0x10, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	movsd	0xe8(%rsp), %xmm14
               	vaddsd	%xmm0, %xmm14, %xmm0
               	movslq	-0xe0(%rbp), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	addsd	%xmm1, %xmm0
               	popq	%rbx
               	leave
               	retq

<main>:
               	subq	$0xc8, %rsp
               	subq	$0xa0, %rsp
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	leaq	0xa0(%rsp), %r9
               	movq	%rax, 0xa0(%rsp)
               	movq	$0x4000, 0xa8(%rsp)     # imm = 0x4000
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0xb0(%rsp)
               	movq	$0xc000, 0xb8(%rsp)     # imm = 0xC000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	leaq	0xa0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movsd	<rip>, %xmm5
               	ucomisd	%xmm5, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm4
               	movsd	<rip>, %xmm6
               	movsd	<rip>, %xmm7
               	leaq	0xc0(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x3ffe, 0xc8(%rsp)     # imm = 0x3FFE
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	leaq	0xd0(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0xd0(%rsp)
               	movq	$0x4000, 0xd8(%rsp)     # imm = 0x4000
               	movsd	<rip>, %xmm0
               	leaq	0xc0(%rsp), %rcx
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x4001, 0xc8(%rsp)     # imm = 0x4001
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movl	$0x1, %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	leaq	0xa0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	leaq	0xb0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xb0(%rsp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xd0(%rsp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xb0(%rsp), %rax
               	leaq	0xd0(%rsp), %rcx
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movl	$0x3, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xd0(%rsp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movsd	<rip>, %xmm0
               	leaq	0xd0(%rsp), %rax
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
               	movl	$0x1, %edi
               	movl	$0x3, %esi
               	movb	$0x1, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xe0(%rsp)
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xf0(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x100(%rsp)
               	movl	$0x4, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x110(%rsp)
               	movl	$0x5, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x120(%rsp)
               	movl	$0x6, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x130(%rsp)
               	movl	$0x7, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xa0(%rsp)
               	movl	$0x8, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xb0(%rsp)
               	movl	$0x9, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xd0(%rsp)
               	movl	$0xa, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xe0(%rsp), %rax
               	leaq	0xf0(%rsp), %rcx
               	leaq	0x100(%rsp), %rdx
               	leaq	0x110(%rsp), %rsi
               	leaq	0x120(%rsp), %rdi
               	leaq	0x130(%rsp), %r8
               	leaq	0xa0(%rsp), %r10
               	movq	%r10, 0x158(%rsp)
               	leaq	0xb0(%rsp), %r10
               	movq	%r10, 0x150(%rsp)
               	leaq	0xd0(%rsp), %r10
               	movq	%r10, 0x148(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rdx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	%rsi, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	%rdi, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	movq	0x158(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x60(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x68(%rsp)
               	movq	0x150(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x70(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x78(%rsp)
               	movq	0x148(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x90(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x98(%rsp)
               	movl	$0xa, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xa0, %rsp
               	addq	$0xc8, %rsp
               	retq
