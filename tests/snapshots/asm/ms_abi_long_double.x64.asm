
ms_abi_long_double.x64:	file format elf64-x86-64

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

<first>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xa0, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm6, 0x10(%rsp)
               	movups	%xmm7, 0x20(%rsp)
               	movups	%xmm8, 0x30(%rsp)
               	movups	%xmm9, 0x40(%rsp)
               	movups	%xmm10, 0x50(%rsp)
               	movups	%xmm11, 0x60(%rsp)
               	movups	%xmm12, 0x70(%rsp)
               	movups	%xmm13, 0x80(%rsp)
               	movups	%xmm14, 0x90(%rsp)
               	movups	%xmm15, 0xa0(%rsp)
               	movq	%rcx, %r9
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
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	vfmadd213sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) + xmm2
               	movups	0x10(%rsp), %xmm6
               	movups	0x20(%rsp), %xmm7
               	movups	0x30(%rsp), %xmm8
               	movups	0x40(%rsp), %xmm9
               	movups	0x50(%rsp), %xmm10
               	movups	0x60(%rsp), %xmm11
               	movups	0x70(%rsp), %xmm12
               	movups	0x80(%rsp), %xmm13
               	movups	0x90(%rsp), %xmm14
               	movups	0xa0(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<fourth>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xb0, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%r14
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movq	%rcx, %rbx
               	movslq	%r8d, %r14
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
               	imull	$0x64, %ebx, %eax
               	movslq	%eax, %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movsd	0xc8(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%r14, %xmm1
               	addsd	%xmm1, %xmm0
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%r14
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<on_stack>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xc8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movsd	%xmm1, 0xd8(%rsp)
               	movsd	%xmm3, 0xd0(%rsp)
               	movq	0x30(%rbp), %r9
               	movss	0x38(%rbp), %xmm14
               	movsd	%xmm14, 0xc8(%rsp)
               	movq	0x40(%rbp), %rbx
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
               	movsd	%xmm0, 0xc0(%rsp)
               	subq	$0x10, %rsp
               	movq	%rbx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	0xc0(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0xc8(%rsp), %xmm14
               	vcvtss2sd	%xmm14, %xmm14, %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0xd8(%rsp), %xmm14
               	vaddsd	<rip>, %xmm14, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	vaddsd	0xd0(%rsp), %xmm1, %xmm1
               	vfmadd231sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<fine>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xb0, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm6, 0x10(%rsp)
               	movups	%xmm7, 0x20(%rsp)
               	movups	%xmm8, 0x30(%rsp)
               	movups	%xmm9, 0x40(%rsp)
               	movups	%xmm10, 0x50(%rsp)
               	movups	%xmm11, 0x60(%rsp)
               	movups	%xmm12, 0x70(%rsp)
               	movups	%xmm13, 0x80(%rsp)
               	movups	%xmm14, 0x90(%rsp)
               	movups	%xmm15, 0xa0(%rsp)
               	movq	%rdx, %r9
               	leaq	-0x10(%rbp), %rax
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	movq	%rcx, -0x10(%rbp)
               	movq	$0x3fff, -0x8(%rbp)     # imm = 0x3FFF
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
               	addq	$0x20, %rsp
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	testl	%eax, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	movups	0x10(%rsp), %xmm6
               	movups	0x20(%rsp), %xmm7
               	movups	0x30(%rsp), %xmm8
               	movups	0x40(%rsp), %xmm9
               	movups	0x50(%rsp), %xmm10
               	movups	0x60(%rsp), %xmm11
               	movups	0x70(%rsp), %xmm12
               	movups	0x80(%rsp), %xmm13
               	movups	0x90(%rsp), %xmm14
               	movups	0xa0(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<half>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xc8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movq	%rcx, %rbx
               	movq	%rdx, %r9
               	leaq	-0x20(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x20(%rbp)
               	movq	$0x4000, -0x18(%rbp)    # imm = 0x4000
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
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x10(%rbp)
               	leaq	-0x10(%rbp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rbx)
               	movq	%rbx, %rax
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<pick>:
               	movq	%rcx, %rax
               	testl	%edx, %edx
               	cmoveq	%r9, %r8
               	movups	(%r8), %xmm5
               	movups	%xmm5, (%rax)
               	retq

<down>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xf8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movq	%rcx, %rbx
               	testl	%edx, %edx
               	je	<addr>
               	leal	-0x1(%rdx), %r10d
               	movq	%r10, 0x108(%rsp)
               	leaq	-0x40(%rbp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, -0x40(%rbp)
               	movq	$0x3fff, -0x38(%rbp)    # imm = 0x3FFF
               	subq	$0x20, %rsp
               	movq	%r8, %r10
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
               	addq	$0x20, %rsp
               	fstpt	-0x30(%rbp)
               	leaq	-0x30(%rbp), %rax
               	leaq	-0x20(%rbp), %r8
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r8)
               	subq	$0x20, %rsp
               	leaq	-0x50(%rbp), %rcx
               	movq	0x128(%rsp), %rdx
               	callq	<addr>
               	addq	$0x20, %rsp
               	leaq	-0x50(%rbp), %r8
               	movups	(%r8), %xmm14
               	movups	%xmm14, (%rbx)
               	movq	%rbx, %rax
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<changed>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xc8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movq	%rcx, %rbx
               	leaq	-0x20(%rbp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, -0x20(%rbp)
               	movq	$0x3fff, -0x18(%rbp)    # imm = 0x3FFF
               	subq	$0x20, %rsp
               	movq	%rbx, %r10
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
               	addq	$0x20, %rsp
               	fstpt	-0x10(%rbp)
               	movq	-0x10(%rbp), %rax
               	movq	%rax, (%rbx)
               	movq	-0x8(%rbp), %rax
               	movq	%rax, 0x8(%rbx)
               	subq	$0x10, %rsp
               	movq	%rbx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<misaligned>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xb8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movq	%rdx, %r9
               	movl	%r9d, %ebx
               	andl	$0xf, %ebx
               	leaq	-0x10(%rbp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, -0x10(%rbp)
               	movq	$0x4000, -0x8(%rbp)     # imm = 0x4000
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
               	addq	$0x20, %rsp
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	addl	%ebx, %eax
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<outer>:
               	subq	$0x58, %rsp
               	subq	$0x20, %rsp
               	movq	0x80(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x88(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	leaq	0x20(%rsp), %rax
               	leaq	0x40(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x30(%rsp), %rcx
               	callq	<addr>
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x60(%rsp)
               	leaq	0x60(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq

<inner>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%rbx
               	movups	%xmm6, 0x20(%rsp)
               	movups	%xmm7, 0x30(%rsp)
               	movups	%xmm8, 0x40(%rsp)
               	movups	%xmm9, 0x50(%rsp)
               	movups	%xmm10, 0x60(%rsp)
               	movups	%xmm11, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm13, 0x90(%rsp)
               	movups	%xmm14, 0xa0(%rsp)
               	movups	%xmm15, 0xb0(%rsp)
               	movq	%rcx, %rbx
               	movq	%rdx, %r9
               	subq	$0x10, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	addq	$0x10, %rsp
               	fstpt	-0x30(%rbp)
               	leaq	-0x30(%rbp), %r9
               	leaq	-0x20(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x20(%rbp)
               	movq	$0x4000, -0x18(%rbp)    # imm = 0x4000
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
               	fmulp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x10(%rbp)
               	leaq	-0x10(%rbp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rbx)
               	movq	%rbx, %rax
               	movups	0x20(%rsp), %xmm6
               	movups	0x30(%rsp), %xmm7
               	movups	0x40(%rsp), %xmm8
               	movups	0x50(%rsp), %xmm9
               	movups	0x60(%rsp), %xmm10
               	movups	0x70(%rsp), %xmm11
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm13
               	movups	0xa0(%rsp), %xmm14
               	movups	0xb0(%rsp), %xmm15
               	popq	%rbx
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<main>:
               	subq	$0x1c8, %rsp            # imm = 0x1C8
               	subq	$0x40, %rsp
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x50(%rsp)
               	movq	$0x4001, 0x58(%rsp)     # imm = 0x4001
               	leaq	0x50(%rsp), %rcx
               	movl	$0x2, %edx
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movsd	<rip>, %xmm1
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x60(%rsp)
               	movq	$0x3fff, 0x68(%rsp)     # imm = 0x3FFF
               	movl	$0x2, %ecx
               	movl	$0x4, %r8d
               	leaq	0x60(%rsp), %r9
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm3
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movss	<rip>, %xmm0
               	movabsq	$-0x2000000000000000, %rcx # imm = 0xE000000000000000
               	movq	%rax, 0x70(%rsp)
               	movq	$0x4001, 0x78(%rsp)     # imm = 0x4001
               	movq	%rcx, 0x80(%rsp)
               	movq	$0x4001, 0x88(%rsp)     # imm = 0x4001
               	leaq	0x70(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x28(%rsp)
               	leaq	0x80(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movl	$0x1, %ecx
               	movl	$0x3, %r8d
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x7fffffffffffffff, %rax # imm = 0x8000000000000001
               	movq	%rax, 0x90(%rsp)
               	movq	$0x3fff, 0x98(%rsp)     # imm = 0x3FFF
               	movl	$0x1, %ecx
               	leaq	0x90(%rsp), %rdx
               	callq	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0xb0(%rsp)
               	movq	$0x4001, 0xb8(%rsp)     # imm = 0x4001
               	leaq	0xa0(%rsp), %rcx
               	leaq	0xb0(%rsp), %rdx
               	callq	<addr>
               	leaq	0x40(%rsp), %r9
               	movq	0xa0(%rsp), %rax
               	movq	%rax, 0x40(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	%rax, 0x48(%rsp)
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4000, 0xa8(%rsp)     # imm = 0x4000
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
               	movl	$0x5, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0xe0(%rsp)
               	movq	$0x4003, 0xe8(%rsp)     # imm = 0x4003
               	leaq	0xa0(%rsp), %rcx
               	leaq	0xe0(%rsp), %rdx
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0xf0(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0xd0(%rsp), %rcx
               	callq	<addr>
               	leaq	0xd0(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x40(%rsp)
               	movq	$0x3fff, 0x48(%rsp)     # imm = 0x3FFF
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
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	leaq	0x100(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0xc0(%rsp), %rcx
               	callq	<addr>
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4000, 0xa8(%rsp)     # imm = 0x4000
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
               	movl	$0x6, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x7fffffffffffffff, %rax # imm = 0x8000000000000001
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rax, 0x110(%rsp)
               	movq	$0x3fff, 0x118(%rsp)    # imm = 0x3FFF
               	movq	%rcx, 0x120(%rsp)
               	movq	$0x4000, 0x128(%rsp)    # imm = 0x4000
               	leaq	0x40(%rsp), %rcx
               	movl	$0x1, %edx
               	leaq	0x110(%rsp), %r8
               	leaq	0x120(%rsp), %r9
               	callq	<addr>
               	leaq	0x40(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x3fff, 0xa8(%rsp)     # imm = 0x3FFF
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
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	movq	%rax, 0x130(%rsp)
               	movq	$0x3fff, 0x138(%rsp)    # imm = 0x3FFF
               	movq	%rcx, 0x140(%rsp)
               	movq	$0x3fff, 0x148(%rsp)    # imm = 0x3FFF
               	leaq	0x40(%rsp), %rcx
               	xorl	%edx, %edx
               	leaq	0x130(%rsp), %r8
               	leaq	0x140(%rsp), %r9
               	callq	<addr>
               	leaq	0x40(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x3fff, 0xa8(%rsp)     # imm = 0x3FFF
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
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x7fffffffffffffff, %rax # imm = 0x8000000000000001
               	movq	%rax, 0x150(%rsp)
               	movq	$0x3fff, 0x158(%rsp)    # imm = 0x3FFF
               	leaq	0x40(%rsp), %rcx
               	movl	$0x14, %edx
               	leaq	0x150(%rsp), %r8
               	callq	<addr>
               	leaq	0x40(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x5800000000000000, %rcx # imm = 0xA800000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4003, 0xa8(%rsp)     # imm = 0x4003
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
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	leaq	0x40(%rsp), %rdx
               	movq	%rax, 0x40(%rsp)
               	movq	$0x4002, 0x48(%rsp)     # imm = 0x4002
               	leaq	0x160(%rsp), %rcx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rax
               	leaq	0x170(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4002, 0xa8(%rsp)     # imm = 0x4002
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
               	movl	$0x9, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0x180(%rsp)
               	movq	$0x4000, 0x188(%rsp)    # imm = 0x4000
               	movl	$0x1, %ecx
               	leaq	0x180(%rsp), %rdx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0x190(%rsp)
               	movq	$0x4001, 0x198(%rsp)    # imm = 0x4001
               	leaq	0x40(%rsp), %rcx
               	leaq	0x190(%rsp), %rdx
               	callq	<addr>
               	leaq	0x40(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4002, 0xa8(%rsp)     # imm = 0x4002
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
               	leaq	0xa0(%rsp), %r9
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0xa0(%rsp)
               	movq	$0x4001, 0xa8(%rsp)     # imm = 0x4001
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4001, 0xa8(%rsp)     # imm = 0x4001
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
               	movl	$0xb, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	leaq	-<rip>, %rax # <addr>
               	leaq	0x1e8(%rsp), %rcx
               	movq	%rax, 0x1e8(%rsp)
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x1f0(%rsp)
               	movq	%rcx, 0x1f8(%rsp)
               	movq	0x1f8(%rsp), %rax
               	movq	(%rax), %r10
               	movq	%r10, 0x1d8(%rsp)
               	movq	0x1f8(%rsp), %rax
               	movq	(%rax), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0x1a0(%rsp)
               	movq	$0x4002, 0x1a8(%rsp)    # imm = 0x4002
               	leaq	0xa0(%rsp), %rcx
               	leaq	0x1a0(%rsp), %rdx
               	callq	*%rax
               	leaq	0xa0(%rsp), %rax
               	leaq	0x1b0(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	movq	0x1d8(%rsp), %r11
               	leaq	0xa0(%rsp), %rcx
               	callq	*%r11
               	leaq	0x40(%rsp), %r9
               	movq	0xa0(%rsp), %rax
               	movq	%rax, 0x40(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	%rax, 0x48(%rsp)
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x4000, 0xa8(%rsp)     # imm = 0x4000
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
               	movq	0x1f8(%rsp), %rax
               	movq	0x8(%rax), %rax
               	movsd	<rip>, %xmm1
               	leaq	0x40(%rsp), %rcx
               	leaq	0x1c0(%rsp), %r9
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%r9)
               	movl	$0x2, %ecx
               	movl	$0x4, %r8d
               	callq	*%rax
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	xorl	%eax, %eax
               	addq	$0x40, %rsp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
