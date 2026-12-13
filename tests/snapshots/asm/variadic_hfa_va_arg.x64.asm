
variadic_hfa_va_arg.x64:	file format elf64-x86-64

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

<sum_d2>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xf0, %rsp
               	movq	%rdi, -0xf0(%rbp)
               	movq	%rsi, -0xe8(%rbp)
               	movq	%rdx, -0xe0(%rbp)
               	movq	%rcx, -0xd8(%rbp)
               	movq	%r8, -0xd0(%rbp)
               	movq	%r9, -0xc8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xc0(%rbp)
               	movups	%xmm1, -0xb0(%rbp)
               	movups	%xmm2, -0xa0(%rbp)
               	movups	%xmm3, -0x90(%rbp)
               	movups	%xmm4, -0x80(%rbp)
               	movups	%xmm5, -0x70(%rbp)
               	movups	%xmm6, -0x60(%rbp)
               	movups	%xmm7, -0x50(%rbp)
               	xorl	%eax, %eax
               	leaq	-0x28(%rbp), %rcx
               	leaq	-0xf0(%rbp), %rdx
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0xf0(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	xorps	%xmm0, %xmm0
               	cmpl	-0xf0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x28(%rbp), %rcx
               	leaq	-0x10(%rbp), %rdx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	cmpq	$0x90, %r10
               	ja	<addr>
               	pushq	%rax
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, (%rdx)
               	addl	$0x10, 0x4(%r11)
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, 0x8(%rdx)
               	addl	$0x10, 0x4(%r11)
               	movq	%rdx, %r10
               	popq	%rax
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rcx
               	leaq	-0x38(%rbp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movsd	(%rcx), %xmm1
               	vmulsd	<rip>, %xmm1, %xmm1
               	vfmadd231sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * mem) + xmm1
               	vaddsd	0x8(%rcx), %xmm1, %xmm0
               	incl	%eax
               	cmpl	-0xf0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x28(%rbp), %rax
               	leave
               	retq

<sum_f4>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xf0, %rsp
               	movq	%rdi, -0xf0(%rbp)
               	movq	%rsi, -0xe8(%rbp)
               	movq	%rdx, -0xe0(%rbp)
               	movq	%rcx, -0xd8(%rbp)
               	movq	%r8, -0xd0(%rbp)
               	movq	%r9, -0xc8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xc0(%rbp)
               	movups	%xmm1, -0xb0(%rbp)
               	movups	%xmm2, -0xa0(%rbp)
               	movups	%xmm3, -0x90(%rbp)
               	movups	%xmm4, -0x80(%rbp)
               	movups	%xmm5, -0x70(%rbp)
               	movups	%xmm6, -0x60(%rbp)
               	movups	%xmm7, -0x50(%rbp)
               	xorl	%eax, %eax
               	leaq	-0x28(%rbp), %rcx
               	leaq	-0xf0(%rbp), %rdx
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0xf0(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	xorps	%xmm0, %xmm0
               	cmpl	-0xf0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x28(%rbp), %rcx
               	leaq	-0x10(%rbp), %rdx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	cmpq	$0x90, %r10
               	ja	<addr>
               	pushq	%rax
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, (%rdx)
               	addl	$0x10, 0x4(%r11)
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, 0x8(%rdx)
               	addl	$0x10, 0x4(%r11)
               	movq	%rdx, %r10
               	popq	%rax
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rcx
               	leaq	-0x38(%rbp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movss	(%rcx), %xmm1
               	vmulss	<rip>, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vfmadd231sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * mem) + xmm1
               	movss	0x4(%rcx), %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	vaddsd	%xmm0, %xmm1, %xmm0
               	movss	0x8(%rcx), %xmm1
               	vmulss	<rip>, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	addsd	%xmm1, %xmm0
               	movss	-0x2c(%rbp), %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	addsd	%xmm1, %xmm0
               	incl	%eax
               	nopl	(%rax,%rax)
               	cmpl	-0xf0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x28(%rbp), %rax
               	leave
               	retq

<straddle>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xe0, %rsp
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
               	leaq	-0x30(%rbp), %rax
               	leaq	-0xe0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xe0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	-0x30(%rbp), %rax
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
               	movsd	(%rax), %xmm0
               	xorl	%eax, %eax
               	cmpl	-0xe0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x30(%rbp), %rcx
               	movq	%rcx, %r11
               	movq	0x8(%r11), %r10
               	addq	$0x18, 0x8(%r11)
               	movq	%r10, %rcx
               	leaq	-0x18(%rbp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rdx)
               	movsd	(%rcx), %xmm1
               	vmulsd	<rip>, %xmm1, %xmm1
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movsd	0x8(%rcx), %xmm1
               	vfmadd231sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
               	vaddsd	0x10(%rcx), %xmm0, %xmm0
               	incl	%eax
               	nop
               	cmpl	-0xe0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x30(%rbp), %rax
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
               	movsd	(%rax), %xmm1
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	leaq	-0x30(%rbp), %rax
               	leave
               	retq

<last_ld>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xe0, %rsp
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
               	leaq	-0xe0(%rbp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xd0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%eax, %eax
               	cmpl	-0xd0(%rbp), %eax
               	jge	<addr>
               	leaq	-0xe0(%rbp), %rcx
               	leaq	-0x18(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	0x8(%r11), %r10
               	addq	$0xf, %r10
               	andq	$-0x10, %r10
               	movq	%r10, 0x8(%r11)
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	incl	%eax
               	cmpl	-0xd0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xe0(%rbp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	leave
               	retq

<mixed>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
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
               	xorl	%eax, %eax
               	leaq	-0x18(%rbp), %rcx
               	leaq	-0xd0(%rbp), %rdx
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	xorps	%xmm0, %xmm0
               	cmpl	-0xd0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	movl	(%rcx), %edx
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0xb0, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x10, 0x4(%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	leaq	-0x20(%rbp), %rsi
               	movq	(%rcx), %r10
               	movq	%r10, (%rsi)
               	imull	$0xa, %edx, %edx
               	movslq	%edx, %rdx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rdx, %xmm1
               	vfmadd231sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * mem) + xmm1
               	vaddsd	(%rcx), %xmm1, %xmm0
               	incl	%eax
               	cmpl	-0xd0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	leave
               	retq

<twice>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x110, %rsp            # imm = 0x110
               	movq	%rdi, -0x110(%rbp)
               	movq	%rsi, -0x108(%rbp)
               	movq	%rdx, -0x100(%rbp)
               	movq	%rcx, -0xf8(%rbp)
               	movq	%r8, -0xf0(%rbp)
               	movq	%r9, -0xe8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xe0(%rbp)
               	movups	%xmm1, -0xd0(%rbp)
               	movups	%xmm2, -0xc0(%rbp)
               	movups	%xmm3, -0xb0(%rbp)
               	movups	%xmm4, -0xa0(%rbp)
               	movups	%xmm5, -0x90(%rbp)
               	movups	%xmm6, -0x80(%rbp)
               	movups	%xmm7, -0x70(%rbp)
               	xorl	%eax, %eax
               	leaq	-0x50(%rbp), %rcx
               	leaq	-0x110(%rbp), %rdx
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0x110(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	leaq	-0x38(%rbp), %rcx
               	leaq	-0x50(%rbp), %rdx
               	pushq	%rax
               	movq	(%rdx), %rax
               	movq	%rax, (%rcx)
               	movq	0x8(%rdx), %rax
               	movq	%rax, 0x8(%rcx)
               	movq	0x10(%rdx), %rax
               	movq	%rax, 0x10(%rcx)
               	popq	%rax
               	xorps	%xmm0, %xmm0
               	cmpl	-0x110(%rbp), %eax
               	jge	<addr>
               	leaq	-0x50(%rbp), %rcx
               	leaq	-0x20(%rbp), %rdx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x90, %r10
               	ja	<addr>
               	pushq	%rax
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, (%rdx)
               	addl	$0x10, 0x4(%r11)
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, 0x8(%rdx)
               	addl	$0x10, 0x4(%r11)
               	movq	%rdx, %r10
               	popq	%rax
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rcx
               	leaq	-0x60(%rbp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movsd	(%rcx), %xmm1
               	vmulsd	<rip>, %xmm1, %xmm1
               	vfmadd231sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * mem) + xmm1
               	vaddsd	0x8(%rcx), %xmm1, %xmm0
               	incl	%eax
               	cmpl	-0x110(%rbp), %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	xorps	%xmm1, %xmm1
               	cmpl	-0x110(%rbp), %eax
               	jge	<addr>
               	leaq	-0x38(%rbp), %rcx
               	leaq	-0x10(%rbp), %rdx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	nop
               	cmpq	$0x90, %r10
               	ja	<addr>
               	pushq	%rax
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, (%rdx)
               	addl	$0x10, 0x4(%r11)
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, 0x8(%rdx)
               	addl	$0x10, 0x4(%r11)
               	movq	%rdx, %r10
               	popq	%rax
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rcx
               	leaq	-0x60(%rbp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movsd	(%rcx), %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	vfmadd231sd	<rip>, %xmm1, %xmm2 # xmm2 = (xmm1 * mem) + xmm2
               	vaddsd	0x8(%rcx), %xmm2, %xmm1
               	incl	%eax
               	cmpl	-0x110(%rbp), %eax
               	jl	<addr>
               	leaq	-0x38(%rbp), %rax
               	leaq	-0x50(%rbp), %rax
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leave
               	retq
               	movabsq	$-0x4010000000000000, %r11 # imm = 0xBFF0000000000000
               	movq	%r11, %xmm0
               	jmp	<addr>

<main>:
               	subq	$0xf8, %rsp
               	subq	$0x90, %rsp
               	leaq	0xe8(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	leaq	0xf8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x108(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x118(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x128(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x140(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x158(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x170(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x90(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xa0(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xd8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0xe0(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movsd	0x8(%r10), %xmm1
               	movl	$0x1, %edi
               	movb	$0x2, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0xe8(%rsp), %r9
               	leaq	0xf8(%rsp), %rax
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movsd	0x8(%r10), %xmm1
               	movq	%rax, %r10
               	movsd	(%r10), %xmm2
               	movsd	0x8(%r10), %xmm3
               	movl	$0x2, %edi
               	movb	$0x4, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0xe8(%rsp), %r9
               	leaq	0xf8(%rsp), %rax
               	leaq	0x108(%rsp), %rcx
               	leaq	0x118(%rsp), %rdx
               	leaq	0x128(%rsp), %rsi
               	movq	%rsi, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movsd	0x8(%r10), %xmm1
               	movq	%rax, %r10
               	movsd	(%r10), %xmm2
               	movsd	0x8(%r10), %xmm3
               	movq	%rcx, %r10
               	movsd	(%r10), %xmm4
               	movsd	0x8(%r10), %xmm5
               	movq	%rdx, %r10
               	movsd	(%r10), %xmm6
               	movsd	0x8(%r10), %xmm7
               	movl	$0x5, %edi
               	movb	$0x8, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0x140(%rsp), %r9
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movsd	0x8(%r10), %xmm1
               	movl	$0x1, %edi
               	movb	$0x2, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0x140(%rsp), %r9
               	leaq	0x158(%rsp), %rax
               	leaq	0x170(%rsp), %rcx
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movsd	0x8(%r10), %xmm1
               	movq	%rax, %r10
               	movsd	(%r10), %xmm2
               	movsd	0x8(%r10), %xmm3
               	movq	%rcx, %r10
               	movsd	(%r10), %xmm4
               	movsd	0x8(%r10), %xmm5
               	movl	$0x3, %edi
               	movb	$0x6, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0x138(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%r9)
               	leaq	0x150(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	0x168(%rsp), %rcx
               	leaq	<rip>, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	0x10(%rdx), %r10
               	movq	%r10, 0x10(%rcx)
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movl	$0x3, %edi
               	movb	$0x2, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0x90(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	fstpt	0xb0(%rsp)
               	leaq	0xb0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x1800000000000000, %rcx # imm = 0xE800000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4001, 0xc8(%rsp)     # imm = 0x4001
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
               	movl	$0x7, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0x90(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x60(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x68(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x70(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x78(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movl	$0x9, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	fstpt	0xb0(%rsp)
               	leaq	0xb0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x1800000000000000, %rcx # imm = 0xE800000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4001, 0xc8(%rsp)     # imm = 0x4001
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
               	movl	$0x8, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0xd8(%rsp), %r9
               	leaq	0xe0(%rsp), %rax
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movq	%rax, %r10
               	movsd	(%r10), %xmm1
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	movl	$0x2, %edx
               	movb	$0x2, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	leaq	0xe8(%rsp), %r9
               	leaq	0xf8(%rsp), %rax
               	leaq	0x108(%rsp), %rcx
               	leaq	0x118(%rsp), %rdx
               	leaq	0x128(%rsp), %rsi
               	movq	%rsi, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movsd	(%r10), %xmm0
               	movsd	0x8(%r10), %xmm1
               	movq	%rax, %r10
               	movsd	(%r10), %xmm2
               	movsd	0x8(%r10), %xmm3
               	movq	%rcx, %r10
               	movsd	(%r10), %xmm4
               	movsd	0x8(%r10), %xmm5
               	movq	%rdx, %r10
               	movsd	(%r10), %xmm6
               	movsd	0x8(%r10), %xmm7
               	movl	$0x5, %edi
               	movb	$0x8, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x90, %rsp
               	addq	$0xf8, %rsp
               	retq
