
long_double_call_shapes.x64:	file format elf64-x86-64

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

<ret_ld>:
               	subq	$0x38, %rsp
               	subq	$0x20, %rsp
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movl	$0x2, %edi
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq

<ret_int>:
               	subq	$0x18, %rsp
               	movl	$0x7, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	(%rsp)
               	leaq	(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x18, %rsp
               	retq

<ret_float>:
               	subq	$0x18, %rsp
               	subq	$0x8, %rsp
               	movss	%xmm0, (%rsp)
               	flds	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	(%rsp)
               	leaq	(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x18, %rsp
               	retq

<mk1>:
               	subq	$0x28, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	0x10(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movq	(%rsp), %rcx
               	movq	%rcx, 0x10(%rsp)
               	movq	0x8(%rsp), %rcx
               	movq	%rcx, 0x18(%rsp)
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x28, %rsp
               	retq

<mk2>:
               	subq	$0x38, %rsp
               	movq	%rdi, 0x20(%rsp)
               	movq	0x40(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x48(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x50(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	movq	0x10(%rsp), %rsi
               	movq	0x18(%rsp), %rdi
               	movq	0x20(%rsp), %rax
               	movq	%rcx, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movq	%rsi, 0x10(%rax)
               	movq	%rdi, 0x18(%rax)
               	addq	$0x38, %rsp
               	retq

<mkn>:
               	subq	$0x28, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	0x10(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movq	(%rsp), %rcx
               	movq	%rcx, 0x10(%rsp)
               	movq	0x8(%rsp), %rcx
               	movq	%rcx, 0x18(%rsp)
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x28, %rsp
               	retq

<mku>:
               	subq	$0x28, %rsp
               	movq	%rdi, 0x10(%rsp)
               	movq	0x30(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	movq	0x10(%rsp), %rax
               	movq	%rcx, (%rax)
               	movq	%rdx, 0x8(%rax)
               	addq	$0x28, %rsp
               	retq

<take1>:
               	subq	$0x38, %rsp
               	subq	$0x20, %rsp
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movl	$0x1, %edi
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq

<take2>:
               	subq	$0x38, %rsp
               	subq	$0x20, %rsp
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x10(%r9), %rax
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
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq

<many>:
               	subq	$0x88, %rsp
               	subq	$0x20, %rsp
               	movq	0xb0(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0xb8(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0xc0(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0xc8(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0xd0(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	movq	0xd8(%rsp), %r10
               	movq	%r10, 0x48(%rsp)
               	movsd	%xmm0, 0x98(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x20(%rsp), %rax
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
               	movsd	0x98(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x70(%rsp)
               	leaq	0x70(%rsp), %r9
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
               	leaq	0x50(%rsp), %r9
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x60(%rsp)
               	movl	$0x5, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x70(%rsp)
               	leaq	0x70(%rsp), %r9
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
               	leaq	0x50(%rsp), %r9
               	leaq	0x40(%rsp), %rax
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
               	leaq	0x80(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x88, %rsp
               	retq

<past>:
               	subq	$0x68, %rsp
               	subq	$0x20, %rsp
               	movq	0xa0(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0xa8(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0xc0(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0xc8(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	addsd	%xmm1, %xmm0
               	addsd	%xmm2, %xmm0
               	addsd	%xmm3, %xmm0
               	addsd	%xmm4, %xmm0
               	addsd	%xmm5, %xmm0
               	addsd	%xmm6, %xmm0
               	addsd	%xmm7, %xmm0
               	movsd	0x90(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	leaq	0x20(%rsp), %rax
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
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	fstpt	0x60(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	fstpt	0x60(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	fstpt	0x60(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	movslq	0xb0(%rsp), %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x60(%rsp)
               	leaq	0x60(%rsp), %r9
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
               	leaq	0x40(%rsp), %r9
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
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x70(%rsp)
               	leaq	0x70(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	addq	$0x68, %rsp
               	retq

<vsum>:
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

<vmix>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x140, %rsp            # imm = 0x140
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
               	pushq	%r14
               	pushq	%rbx
               	movq	0x10(%rbp), %r10
               	movq	%r10, -0x140(%rbp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, -0x138(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x140(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x20(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0x140(%rbp), %rax
               	movq	%rax, -0x130(%rbp)
               	movq	-0x138(%rbp), %rax
               	movq	%rax, -0x128(%rbp)
               	xorl	%ebx, %ebx
               	cmpl	-0xd0(%rbp), %ebx
               	jge	<addr>
               	leaq	-0x130(%rbp), %r14
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movl	(%r11), %r10d
               	nop
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rax
               	movslq	(%rax), %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x120(%rbp)
               	leaq	-0x120(%rbp), %r9
               	subq	$0x20, %rsp
               	movq	%r14, %r10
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
               	fstpt	-0x110(%rbp)
               	movq	-0x110(%rbp), %rax
               	movq	%rax, -0x130(%rbp)
               	movq	-0x108(%rbp), %rax
               	movq	%rax, -0x128(%rbp)
               	leaq	-0x130(%rbp), %r9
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
               	fstpt	-0x100(%rbp)
               	movq	-0x100(%rbp), %rax
               	movq	%rax, -0x130(%rbp)
               	movq	-0xf8(%rbp), %rax
               	movq	%rax, -0x128(%rbp)
               	leaq	-0x130(%rbp), %r14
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
               	movsd	(%rax), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	-0xf0(%rbp)
               	leaq	-0xf0(%rbp), %r9
               	subq	$0x20, %rsp
               	movq	%r14, %r10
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
               	fstpt	-0xe0(%rbp)
               	movq	-0xe0(%rbp), %rax
               	movq	%rax, -0x130(%rbp)
               	movq	-0xd8(%rbp), %rax
               	movq	%rax, -0x128(%rbp)
               	incl	%ebx
               	cmpl	-0xd0(%rbp), %ebx
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x130(%rbp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	popq	%rbx
               	popq	%r14
               	leave
               	retq

<first>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x100, %rsp            # imm = 0x100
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
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xd0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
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
               	movslq	-0xd0(%rbp), %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0xf0(%rbp)
               	leaq	-0xf0(%rbp), %r9
               	leaq	-0x100(%rbp), %rax
               	subq	$0x20, %rsp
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
               	addq	$0x20, %rsp
               	fstpt	-0xe0(%rbp)
               	leaq	-0xe0(%rbp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	leave
               	retq

<rec>:
               	subq	$0x60, %rsp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	0x90(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x98(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	testl	%edi, %edi
               	je	<addr>
               	leal	-0x1(%rdi), %eax
               	movslq	%eax, %rbx
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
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
               	leaq	0x50(%rsp), %rax
               	leaq	0x70(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	testq	%rbx, %rbx
               	je	<addr>
               	leal	-0x1(%rbx), %eax
               	movslq	%eax, %rbx
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	leaq	0x70(%rsp), %rax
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
               	leaq	0x50(%rsp), %rax
               	leaq	0x70(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	nopl	(%rax)
               	testq	%rbx, %rbx
               	je	<addr>
               	decl	%ebx
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	leaq	0x70(%rsp), %rax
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
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	fstpt	0x50(%rsp)
               	movq	0x50(%rsp), %rdx
               	movq	0x58(%rsp), %rcx
               	leaq	0x60(%rsp), %rax
               	movq	%rdx, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movq	0x50(%rsp), %rdx
               	movq	0x58(%rsp), %rcx
               	jmp	<addr>
               	movq	0x50(%rsp), %rdx
               	movq	0x58(%rsp), %rcx
               	jmp	<addr>
               	leaq	0x30(%rsp), %rax
               	jmp	<addr>

<halve>:
               	vdivsd	<rip>, %xmm0, %xmm0
               	retq

<main>:
               	subq	$0x138, %rsp            # imm = 0x138
               	subq	$0x90, %rsp
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	leaq	0x90(%rsp), %r9
               	movq	%rax, 0x90(%rsp)
               	movq	$0x4000, 0x98(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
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
               	movl	$0x1, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x2000000000000000, %rcx # imm = 0xE000000000000000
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
               	movl	$0x2, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movss	<rip>, %xmm0
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x3fff, 0xc8(%rsp)     # imm = 0x3FFF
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
               	movl	$0x3, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xc0(%rsp), %r9
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x4000, 0xc8(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4000, 0xc8(%rsp)     # imm = 0x4000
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
               	movl	$0x4, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xf0(%rsp), %r9
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0xf0(%rsp)
               	movq	$0x3fff, 0xf8(%rsp)     # imm = 0x3FFF
               	leaq	0xa0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xa0(%rsp)
               	movq	$0x3ffe, 0xa8(%rsp)     # imm = 0x3FFE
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
               	leaq	0xc0(%rsp), %rdi
               	callq	<addr>
               	leaq	0xc0(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x3fff, 0xc8(%rsp)     # imm = 0x3FFF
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
               	leaq	0xa0(%rsp), %rax
               	leaq	0x10(%rax), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x3ffe, 0xc8(%rsp)     # imm = 0x3FFE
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
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xc0(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x4001, 0xc8(%rsp)     # imm = 0x4001
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xf0(%rsp)
               	leaq	0xf0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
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
               	movl	$0x6, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xc0(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x4002, 0xc8(%rsp)     # imm = 0x4002
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	leaq	0xf0(%rsp), %rdi
               	callq	<addr>
               	leaq	0xf0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4002, 0xc8(%rsp)     # imm = 0x4002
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
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xc0(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xf0(%rsp)
               	leaq	0xf0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x5000000000000000, %rcx # imm = 0xB000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4002, 0xc8(%rsp)     # imm = 0x4002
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
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xa0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	fstpt	0xf0(%rsp)
               	leaq	0xf0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x3ffe, 0xc8(%rsp)     # imm = 0x3FFE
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
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x100(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x100(%rsp)
               	movq	$0x4000, 0x108(%rsp)    # imm = 0x4000
               	movsd	<rip>, %xmm0
               	leaq	0xf0(%rsp), %rcx
               	movq	%rax, 0xf0(%rsp)
               	movq	$0x4001, 0xf8(%rsp)     # imm = 0x4001
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rdx # imm = 0xC000000000000000
               	movq	%rdx, 0xc0(%rsp)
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
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movl	$0x1, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x5800000000000000, %rcx # imm = 0xA800000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4003, 0xc8(%rsp)     # imm = 0x4003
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
               	movl	$0xa, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm4
               	movsd	<rip>, %xmm5
               	movsd	<rip>, %xmm6
               	movsd	<rip>, %xmm7
               	movsd	<rip>, %xmm8
               	leaq	0xf0(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movq	%rcx, 0xf0(%rsp)
               	movq	$0x4002, 0xf8(%rsp)     # imm = 0x4002
               	leaq	0xc0(%rsp), %rcx
               	movabsq	$-0x8000000000000000, %rdx # imm = 0x8000000000000000
               	movq	%rdx, 0xc0(%rsp)
               	movq	$0x3ffe, 0xc8(%rsp)     # imm = 0x3FFE
               	movq	%xmm8, %r10
               	movq	%r10, (%rsp)
               	movq	$0x1, 0x20(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movl	$0x1, %edi
               	movl	$0x1, %esi
               	movl	$0x1, %edx
               	movl	$0x1, %ecx
               	movl	$0x1, %r8d
               	movl	$0x1, %r9d
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x600000000000000, %rcx # imm = 0xFA00000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4004, 0xc8(%rsp)     # imm = 0x4004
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
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x100(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x100(%rsp)
               	movq	$0x3fff, 0x108(%rsp)    # imm = 0x3FFF
               	leaq	0xf0(%rsp), %rcx
               	movq	%rax, 0xf0(%rsp)
               	movq	$0x4000, 0xf8(%rsp)     # imm = 0x4000
               	leaq	0xc0(%rsp), %rdx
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
               	movq	%rdx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movl	$0x3, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x2000000000000000, %rcx # imm = 0xE000000000000000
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
               	movl	$0xc, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x100(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x100(%rsp)
               	movq	$0x3ffe, 0x108(%rsp)    # imm = 0x3FFE
               	leaq	0xf0(%rsp), %rcx
               	movq	%rax, 0xf0(%rsp)
               	movq	$0x4000, 0xf8(%rsp)     # imm = 0x4000
               	movsd	<rip>, %xmm0
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rdx # imm = 0xA000000000000000
               	movq	%rdx, 0xc0(%rsp)
               	movq	$0x4001, 0xc8(%rsp)     # imm = 0x4001
               	movsd	<rip>, %xmm1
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
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	movl	$0x4, %edx
               	movb	$0x2, %al
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x5400000000000000, %rcx # imm = 0xAC00000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4003, 0xc8(%rsp)     # imm = 0x4003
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
               	movl	$0xd, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xc0(%rsp), %r9
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x3fff, 0xc8(%rsp)     # imm = 0x3FFF
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	*<rip> # <addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4000, 0xc8(%rsp)     # imm = 0x4000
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
               	movl	$0xe, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0xc0(%rsp), %r9
               	movabsq	$-0x7000000000000000, %rax # imm = 0x9000000000000000
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x4002, 0xc8(%rsp)     # imm = 0x4002
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	*<rip> # <addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x7000000000000000, %rcx # imm = 0x9000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4002, 0xc8(%rsp)     # imm = 0x4002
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
               	movl	$0xf, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x110(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x110(%rsp)
               	movq	$0x3fff, 0x118(%rsp)    # imm = 0x3FFF
               	leaq	0x120(%rsp), %rcx
               	movq	%rax, 0x120(%rsp)
               	movq	$0x3fff, 0x128(%rsp)    # imm = 0x3FFF
               	leaq	0x130(%rsp), %rdx
               	movq	%rax, 0x130(%rsp)
               	movq	$0x3fff, 0x138(%rsp)    # imm = 0x3FFF
               	leaq	0x140(%rsp), %rsi
               	movq	%rax, 0x140(%rsp)
               	movq	$0x3fff, 0x148(%rsp)    # imm = 0x3FFF
               	leaq	0x150(%rsp), %rdi
               	movq	%rax, 0x150(%rsp)
               	movq	$0x3fff, 0x158(%rsp)    # imm = 0x3FFF
               	leaq	0x160(%rsp), %r8
               	movq	%rax, 0x160(%rsp)
               	movq	$0x3fff, 0x168(%rsp)    # imm = 0x3FFF
               	leaq	0x100(%rsp), %r10
               	movq	%r10, 0x188(%rsp)
               	movq	%rax, 0x100(%rsp)
               	movq	$0x3fff, 0x108(%rsp)    # imm = 0x3FFF
               	leaq	0xf0(%rsp), %r10
               	movq	%r10, 0x180(%rsp)
               	movq	%rax, 0xf0(%rsp)
               	movq	$0x3fff, 0xf8(%rsp)     # imm = 0x3FFF
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, 0x178(%rsp)
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x3ffe, 0xc8(%rsp)     # imm = 0x3FFE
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
               	movq	0x188(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x60(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x68(%rsp)
               	movq	0x180(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x70(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x78(%rsp)
               	movq	0x178(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movl	$0x9, %edi
               	movb	$0x0, %al
               	callq	*<rip> # <addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x7800000000000000, %rcx # imm = 0x8800000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4002, 0xc8(%rsp)     # imm = 0x4002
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
               	movl	$0x10, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1, 0x190(%rsp)
               	leaq	0x90(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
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
               	fmulp	%st, %st(1)
               	fstpt	0xc0(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0xa0(%rsp)
               	movq	%rcx, 0xa8(%rsp)
               	movl	$0x9, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	$0x11, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movq	0x90(%rsp), %rax
               	movq	0x98(%rsp), %rcx
               	movq	%rax, 0xa0(%rsp)
               	movq	%rcx, 0xa8(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	$0x12, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	xorl	%edi, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	%rax, 0xe0(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	%rax, 0xe8(%rsp)
               	xorl	%edi, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x160(%rsp)
               	leaq	0x160(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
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
               	fmulp	%st, %st(1)
               	fstpt	0xc0(%rsp)
               	leaq	0x100(%rsp), %r9
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0x100(%rsp)
               	movq	%rcx, 0x108(%rsp)
               	leaq	0xe0(%rsp), %rax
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
               	fstpt	0xf0(%rsp)
               	movq	0xf0(%rsp), %rax
               	movq	%rax, 0xe0(%rsp)
               	movq	0xf8(%rsp), %rax
               	movq	%rax, 0xe8(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x160(%rsp)
               	leaq	0x160(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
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
               	fmulp	%st, %st(1)
               	fstpt	0xc0(%rsp)
               	leaq	0x100(%rsp), %r9
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0x100(%rsp)
               	movq	%rcx, 0x108(%rsp)
               	leaq	0xe0(%rsp), %rax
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
               	fstpt	0xf0(%rsp)
               	movq	0xf0(%rsp), %rax
               	movq	%rax, 0xe0(%rsp)
               	movq	0xf8(%rsp), %rax
               	movq	%rax, 0xe8(%rsp)
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x160(%rsp)
               	leaq	0x160(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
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
               	fmulp	%st, %st(1)
               	fstpt	0xc0(%rsp)
               	leaq	0x100(%rsp), %r9
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0x100(%rsp)
               	movq	%rcx, 0x108(%rsp)
               	leaq	0xe0(%rsp), %rax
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
               	fstpt	0xf0(%rsp)
               	movq	0xf0(%rsp), %rax
               	movq	%rax, 0xe0(%rsp)
               	movq	0xf8(%rsp), %rax
               	movq	%rax, 0xe8(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x160(%rsp)
               	leaq	0x160(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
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
               	fmulp	%st, %st(1)
               	fstpt	0xc0(%rsp)
               	leaq	0x100(%rsp), %r9
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0x100(%rsp)
               	movq	%rcx, 0x108(%rsp)
               	leaq	0xe0(%rsp), %rax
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
               	fstpt	0xf0(%rsp)
               	movq	0xf0(%rsp), %rax
               	movq	%rax, 0xe0(%rsp)
               	movq	0xf8(%rsp), %rax
               	movq	%rax, 0xe8(%rsp)
               	movl	$0xe, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xe0(%rsp), %rax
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
               	movl	$0x13, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movslq	0x190(%rsp), %r10
               	movq	%r10, 0x188(%rsp)
               	movl	$0x5, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	cmpq	$0x0, 0x188(%rsp)
               	je	<addr>
               	movq	0x90(%rsp), %rcx
               	movq	0x98(%rsp), %rax
               	movq	%rcx, 0xa0(%rsp)
               	movq	%rax, 0xa8(%rsp)
               	movl	$0x3, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	0x190(%rsp), %r10d
               	movq	%r10, 0x188(%rsp)
               	movl	$0x5, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	cmpl	$0x0, 0x188(%rsp)
               	jne	<addr>
               	movq	0x90(%rsp), %rcx
               	movq	0x98(%rsp), %rax
               	movq	%rcx, 0xa0(%rsp)
               	movq	%rax, 0xa8(%rsp)
               	movl	$0x5, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	$0x14, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x90(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x2, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	movl	$0x5, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	$0x15, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x90(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x3, %edi
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	movl	$0x18, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	$0x16, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x90(%rsp), %rax
               	leaq	0xa0(%rsp), %r9
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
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
               	fmulp	%st, %st(1)
               	fstpt	0xc0(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0xf0(%rsp)
               	movq	%rcx, 0xf8(%rsp)
               	movl	$0x1, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	leaq	0xa0(%rsp), %r9
               	movq	%rax, 0xa0(%rsp)
               	movq	%rcx, 0xa8(%rsp)
               	leaq	0xf0(%rsp), %rax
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
               	fstpt	0xc0(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rcx
               	movq	%rax, 0xa0(%rsp)
               	movq	%rcx, 0xa8(%rsp)
               	movl	$0xa, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	leaq	0xa0(%rsp), %rax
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
               	movl	$0x17, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x198(%rsp)
               	movl	$0x3f000000, 0x1a0(%rsp) # imm = 0x3F000000
               	movsd	0x198(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	*<rip> # <addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4000, 0xc8(%rsp)     # imm = 0x4000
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
               	movss	0x1a0(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movss	%xmm0, (%rsp)
               	flds	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	*<rip> # <addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x3fff, 0xc8(%rsp)     # imm = 0x3FFF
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
               	movl	$0x2, %edi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	*<rip> # <addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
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
               	movl	$0x18, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	leaq	0x90(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	callq	*<rip> # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x19, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movsd	0x198(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0xc0(%rsp)
               	leaq	0xc0(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0xa0(%rsp)
               	leaq	0xa0(%rsp), %r9
               	leaq	0xc0(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0xc0(%rsp)
               	movq	$0x4000, 0xc8(%rsp)     # imm = 0x4000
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
               	leaq	0x90(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	xorl	%eax, %eax
               	addq	$0x90, %rsp
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movq	0xc0(%rsp), %rcx
               	movq	0xc8(%rsp), %rax
               	jmp	<addr>
               	movq	0xc0(%rsp), %rcx
               	movq	0xc8(%rsp), %rax
               	jmp	<addr>
