
unprototyped_calls_pass_aggregates.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	subq	$0x20, %rsp
               	leaq	0x48(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	movss	<rip>, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movss	<rip>, %xmm1
               	vaddss	<rip>, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	movsd	<rip>, %xmm2
               	movsd	%xmm0, 0x48(%rsp)
               	movsd	%xmm1, 0x50(%rsp)
               	movsd	%xmm2, 0x58(%rsp)
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	ucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movsd	0x58(%rsp), %xmm0
               	ucomisd	%xmm2, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	movss	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movss	%xmm0, (%rsp)
               	flds	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x30(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	0x30(%rsp), %rax
               	movq	0x38(%rsp), %rcx
               	movq	%rax, 0x20(%rsp)
               	movq	%rcx, 0x28(%rsp)
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x1900000000000000, %rcx # imm = 0xE700000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x4005, 0x38(%rsp)     # imm = 0x4005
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
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	movss	<rip>, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	addsd	%xmm1, %xmm0
               	movss	<rip>, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0x48(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0x50(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0x58(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq

<make>:
               	movl	%edi, %eax
               	shlq	$0x20, %rsi
               	orq	%rsi, %rax
               	retq

<large>:
               	subq	$0x38, %rsp
               	movq	0x40(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x48(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x50(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	%rdi, %rax
               	movslq	%esi, %rsi
               	shrq	$0x20, %rdx
               	leaq	0x8(%rsp), %rcx
               	cvttsd2si	%xmm0, %rdi
               	addq	%rdi, %rsi
               	addq	0x28(%rsp), %rsi
               	movslq	%edx, %rdx
               	addq	%rsi, %rdx
               	movq	%rdx, 0x10(%rsp)
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	0x20(%rcx), %r10
               	movq	%r10, 0x20(%rax)
               	addq	$0x38, %rsp
               	retq

<back>:
               	subq	$0x18, %rsp
               	movsd	%xmm0, 0x8(%rsp)
               	movq	%rdi, %rax
               	movsbq	%sil, %rsi
               	vcvtsd2ss	%xmm1, %xmm1, %xmm0
               	movss	0x8(%rsp), %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	movss	0xc(%rsp), %xmm2
               	vaddss	%xmm0, %xmm2, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rsi, %xmm2
               	movsd	%xmm1, (%rax)
               	movsd	%xmm0, 0x8(%rax)
               	movsd	%xmm2, 0x10(%rax)
               	addq	$0x18, %rsp
               	retq

<wide>:
               	subq	$0x48, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movsbq	%sil, %rsi
               	cvtsd2ss	%xmm0, %xmm0
               	movslq	%edi, %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	vaddss	%xmm0, %xmm1, %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rsi, %xmm1
               	addss	%xmm1, %xmm0
               	movq	0x20(%rsp), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	addss	%xmm1, %xmm0
               	subq	$0x8, %rsp
               	movss	%xmm0, (%rsp)
               	flds	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	(%rsp)
               	leaq	(%rsp), %rax
               	movq	%rax, %rcx
               	fldt	(%rcx)
               	addq	$0x48, %rsp
               	retq

<sum>:
               	subq	$0x28, %rsp
               	movsd	%xmm1, (%rsp)
               	movq	0x30(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x40(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movswq	%dx, %rdx
               	movsbq	%dil, %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	vaddsd	%xmm0, %xmm1, %xmm0
               	movslq	%esi, %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	addsd	%xmm1, %xmm0
               	movss	(%rsp), %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	addsd	%xmm1, %xmm0
               	movss	0x4(%rsp), %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0x8(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0x10(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	0x18(%rsp), %xmm1
               	addsd	%xmm1, %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rdx, %xmm1
               	addsd	%xmm1, %xmm0
               	addq	$0x28, %rsp
               	retq

<many>:
               	subq	$0x48, %rsp
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x80(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x90(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x98(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	leal	(%rdi,%rsi), %eax
               	addl	%edx, %eax
               	addl	%ecx, %eax
               	addl	%r8d, %eax
               	addl	%r9d, %eax
               	addl	0x50(%rsp), %eax
               	movslq	%eax, %rax
               	cvttsd2si	%xmm0, %rcx
               	addq	%rcx, %rax
               	movslq	0x38(%rsp), %rcx
               	addq	%rcx, %rax
               	movslq	0x3c(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	0x18(%rsp), %rax
               	movswq	0x88(%rsp), %rcx
               	addq	%rcx, %rax
               	movslq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	$0x48, %rsp
               	retq
