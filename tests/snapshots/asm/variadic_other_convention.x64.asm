
variadic_other_convention.x64:	file format elf64-x86-64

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

<read_s1>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x38, %rsp
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movzbq	(%rdx), %rdx
               	imull	$0xa, %ecx, %esi
               	incl	%esi
               	movsbq	%dl, %rdx
               	cmpl	%esi, %edx
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	leave
               	retq

<read_s2>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movzbq	(%rdx), %rsi
               	movzbq	0x1(%rdx), %rdi
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	movsbq	%sil, %rsi
               	cmpl	%edx, %esi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movsbq	%dil, %rsi
               	incl	%edx
               	cmpl	%edx, %esi
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_s3>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	addq	$0x8, (%r11)
               	movq	(%rdx), %rdx
               	movzbq	(%rdx), %rsi
               	movzbq	0x1(%rdx), %rdi
               	movzbq	0x2(%rdx), %r8
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	movsbq	%sil, %rsi
               	cmpl	%edx, %esi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movsbq	%dil, %rsi
               	leal	0x1(%rdx), %edi
               	cmpl	%edi, %esi
               	jne	<addr>
               	movsbq	%r8b, %rsi
               	addl	$0x2, %edx
               	cmpl	%edx, %esi
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_s4>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movzwq	(%rdx), %rsi
               	movzwq	0x2(%rdx), %rdi
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	movswq	%si, %rsi
               	cmpl	%edx, %esi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movswq	%di, %rsi
               	incl	%edx
               	cmpl	%edx, %esi
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_s8>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %esi
               	movl	0x4(%rdx), %edi
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	cmpl	%edx, %esi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	incl	%edx
               	cmpl	%edx, %edi
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_s12>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	addq	$0x8, (%r11)
               	movq	(%rdx), %rdx
               	movl	(%rdx), %esi
               	movl	0x4(%rdx), %edi
               	movl	0x8(%rdx), %r8d
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	cmpl	%edx, %esi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	leal	0x1(%rdx), %esi
               	cmpl	%esi, %edi
               	jne	<addr>
               	addl	$0x2, %edx
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_s16>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	addq	$0x8, (%r11)
               	movq	(%rdx), %rdx
               	movq	(%rdx), %rsi
               	movq	0x8(%rdx), %rdi
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rsi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	incl	%edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rdi
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_s40>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x30, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	addq	$0x8, (%r11)
               	movq	(%rdx), %rdx
               	movq	(%rdx), %rsi
               	movq	0x8(%rdx), %rdi
               	movq	0x10(%rdx), %r8
               	movq	0x18(%rdx), %r9
               	movq	0x20(%rdx), %r10
               	imull	$0xa, %ecx, %edx
               	incl	%edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rsi
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	leal	0x1(%rdx), %esi
               	movslq	%esi, %rsi
               	cmpq	%rsi, %rdi
               	jne	<addr>
               	leal	0x2(%rdx), %esi
               	movslq	%esi, %rsi
               	cmpq	%rsi, %r8
               	jne	<addr>
               	leal	0x3(%rdx), %esi
               	movslq	%esi, %rsi
               	cmpq	%rsi, %r9
               	jne	<addr>
               	addl	$0x4, %edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %r10
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_d16>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0x40, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x18(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	andl	%edx, %eax
               	leaq	-0x18(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movl	(%rdx), %edx
               	leal	0x64(%rcx), %esi
               	cmpl	%esi, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	leaq	-0x18(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	leaq	0x8(%rdx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	andl	%edx, %eax
               	incq	%rcx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	leaq	%cs:-0x18(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	addq	$0x8, (%r11)
               	movq	(%rdx), %rdx
               	leaq	-0x10(%rbp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	imull	$0xa, %ecx, %esi
               	incl	%esi
               	movslq	%esi, %rsi
               	movsd	(%rdx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rsi, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movsd	0x8(%rdx), %xmm0
               	leal	0x1(%rsi), %edx
               	movslq	%edx, %rdx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rdx, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x1, %edx
               	jmp	<addr>
               	leaq	-0x18(%rbp), %rcx
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<read_long_double>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0xe8, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movups	%xmm6, 0x30(%rsp)
               	movups	%xmm7, 0x40(%rsp)
               	movups	%xmm8, 0x50(%rsp)
               	movups	%xmm9, 0x60(%rsp)
               	movups	%xmm10, 0x70(%rsp)
               	movups	%xmm11, 0x80(%rsp)
               	movups	%xmm12, 0x90(%rsp)
               	movups	%xmm13, 0xa0(%rsp)
               	movups	%xmm14, 0xb0(%rsp)
               	movups	%xmm15, 0xc0(%rsp)
               	leaq	-0x8(%rbp), %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	$0x1, %r14d
               	xorl	%ebx, %ebx
               	cmpl	0x10(%rbp), %ebx
               	jge	<addr>
               	leaq	-0x8(%rbp), %rax
               	movq	(%rax), %r15
               	addq	$0x8, (%rax)
               	movq	(%r15), %r15
               	movq	%rbx, %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x40(%rbp)
               	leaq	-0x40(%rbp), %r9
               	leaq	-0x30(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x30(%rbp)
               	movq	$0x3ffd, -0x28(%rbp)    # imm = 0x3FFD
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
               	fstpt	-0x20(%rbp)
               	leaq	-0x20(%rbp), %r9
               	subq	$0x20, %rsp
               	movq	%r15, %r10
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
               	addq	$0x20, %rsp
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	andl	%r14d, %eax
               	leaq	-0x8(%rbp), %rcx
               	movq	%rcx, %r11
               	movq	(%r11), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%r11)
               	movl	(%rcx), %ecx
               	leal	0x64(%rbx), %edx
               	cmpl	%edx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	leaq	-0x8(%rbp), %rcx
               	movq	%rcx, %r11
               	movq	(%r11), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%r11)
               	movsd	(%rcx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rbx, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%r14b
               	movzbq	%r14b, %r14
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r14
               	andl	%eax, %r14d
               	incq	%rbx
               	cmpl	0x10(%rbp), %ebx
               	jl	<addr>
               	leaq	-0x8(%rbp), %rax
               	movq	%r14, %rax
               	movups	0x30(%rsp), %xmm6
               	movups	0x40(%rsp), %xmm7
               	movups	0x50(%rsp), %xmm8
               	movups	0x60(%rsp), %xmm9
               	movups	0x70(%rsp), %xmm10
               	movups	0x80(%rsp), %xmm11
               	movups	0x90(%rsp), %xmm12
               	movups	0xa0(%rsp), %xmm13
               	movups	0xb0(%rsp), %xmm14
               	movups	0xc0(%rsp), %xmm15
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq

<all>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x20, %rsp
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	(%rbx), %rax
               	addq	$0x8, (%rbx)
               	movq	(%rax), %rax
               	cmpb	$0x1, (%rax)
               	je	<addr>
               	xorl	%eax, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	movsd	(%rcx), %xmm0
               	ucomisd	<rip>, %xmm0
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	addq	$0x8, (%rbx)
               	movq	(%rcx), %rcx
               	cmpq	$0x3, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	movq	(%rcx), %rcx
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	cmpb	$0x5, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	addq	$0x8, (%rbx)
               	movq	(%rcx), %rcx
               	leaq	-0x10(%rbp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movsd	(%rcx), %xmm0
               	ucomisd	<rip>, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	xorl	%ecx, %ecx
               	testq	%rdx, %rdx
               	je	<addr>
               	cmpq	$0x7, -0x8(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%eax, %ecx
               	movq	(%rbx), %rax
               	addq	$0x8, (%rbx)
               	movq	(%rax), %rax
               	cmpl	$0x8, (%rax)
               	je	<addr>
               	xorl	%eax, %eax
               	movl	%ecx, %r14d
               	andl	%eax, %r14d
               	movq	(%rbx), %r9
               	addq	$0x8, (%rbx)
               	movq	(%r9), %r9
               	leaq	-0x20(%rbp), %rax
               	movabsq	$-0x6400000000000000, %rcx # imm = 0x9C00000000000000
               	movq	%rcx, -0x20(%rbp)
               	movq	$0x4002, -0x18(%rbp)    # imm = 0x4002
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
               	sete	%al
               	movzbq	%al, %rax
               	andl	%r14d, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	cmpl	$0xa, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	addq	$0x8, (%rbx)
               	movq	(%rcx), %rcx
               	movsd	(%rcx), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	addq	$0x8, (%rbx)
               	movq	(%rcx), %rcx
               	cmpq	$0xc, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	movq	(%rcx), %rcx
               	cmpb	$0x79, (%rcx)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	cmpb	$0xd, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	movq	(%rbx), %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, (%rbx)
               	cmpw	$0xe, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andl	%ecx, %eax
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	cmpw	$0xf, 0x2(%rcx)
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpb	$0xe, 0x1(%rcx)
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpq	$0xd, 0x8(%rcx)
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	movsd	0x8(%rcx), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpl	$0xb, 0x4(%rcx)
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpl	$0x9, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0xa, 0x8(%rax)
               	jne	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpq	$0x4, 0x8(%rcx)
               	jne	<addr>
               	cmpq	$0x5, 0x10(%rcx)
               	jne	<addr>
               	cmpq	$0x6, 0x18(%rcx)
               	jne	<addr>
               	cmpq	$0x7, 0x20(%rcx)
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpb	$0x2, 0x1(%rax)
               	jne	<addr>
               	cmpb	$0x3, 0x2(%rax)
               	jne	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>

<read_all>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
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
               	leaq	-0x8(%rbp), %rax
               	leaq	0x20(%rbp), %rcx
               	leaq	0x28(%rbp), %r10
               	movq	%r10, (%rax)
               	movsd	0x10(%rbp), %xmm0
               	ucomisd	<rip>, %xmm0
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x9, 0x18(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	0x20(%rbp), %rcx
               	cmpb	$0x78, (%rcx)
               	sete	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	-0x8(%rbp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	leaq	-0x8(%rbp), %rcx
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
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>

<rest>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x30, %rsp
               	movq	%rsi, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%rcx)
               	xorl	%eax, %eax
               	addq	$0x8, %rcx
               	leaq	-0x30(%rbp), %rdx
               	movq	(%rdx), %r10
               	movq	%r10, (%rcx)
               	leaq	-0x18(%rbp), %rcx
               	leaq	0x8(%rcx), %rdx
               	movq	%rax, %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	imulq	$0xa, %rcx, %rcx
               	movq	(%rdx), %rsi
               	addq	$0x8, (%rdx)
               	movq	(%rsi), %rsi
               	movslq	0x8(%rsi), %rsi
               	addq	%rsi, %rcx
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	addq	$0x8, %rax
               	cmpq	$0x1, -0x18(%rbp)
               	jne	<addr>
               	cmpq	$0x2, -0x8(%rbp)
               	jne	<addr>
               	movq	%rcx, %rax
               	leave
               	retq
               	movq	$-0x1, %rcx
               	jmp	<addr>

<copied>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movq	%rcx, 0x10(%rbp)
               	movq	%rdx, 0x18(%rbp)
               	movq	%r8, 0x20(%rbp)
               	movq	%r9, 0x28(%rbp)
               	subq	$0xc0, %rsp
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
               	leaq	-0x18(%rbp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	addq	$0x8, %rax
               	leaq	0x10(%rbp), %rcx
               	leaq	0x18(%rbp), %r10
               	movq	%r10, (%rax)
               	movl	0x10(%rbp), %edi
               	movq	-0x10(%rbp), %rsi
               	callq	<addr>
               	leaq	-0x20(%rbp), %rcx
               	leaq	-0x18(%rbp), %rdx
               	addq	$0x8, %rdx
               	movq	(%rdx), %r10
               	movq	%r10, (%rcx)
               	xorl	%ecx, %ecx
               	cmpl	0x10(%rbp), %ecx
               	jge	<addr>
               	imulq	$0xa, %rax, %rax
               	leaq	-0x20(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	(%r11), %rdx
               	addq	$0x8, (%r11)
               	movq	(%rdx), %rdx
               	movslq	0x4(%rdx), %rdx
               	addq	%rdx, %rax
               	incl	%ecx
               	cmpl	0x10(%rbp), %ecx
               	jl	<addr>
               	leaq	-0x20(%rbp), %rcx
               	leaq	-0x18(%rbp), %rcx
               	addq	$0x8, %rcx
               	cmpq	$0x1, -0x18(%rbp)
               	jne	<addr>
               	cmpq	$0x2, -0x8(%rbp)
               	jne	<addr>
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
               	movq	$-0x1, %rax
               	jmp	<addr>

<given>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x60, %rsp
               	pushq	%rdi
               	pushq	%rsi
               	movups	%xmm14, 0x10(%rsp)
               	movups	%xmm15, 0x20(%rsp)
               	leaq	-0x38(%rbp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rsi), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	0x20(%rsi), %r10
               	movq	%r10, 0x20(%rax)
               	xorl	%esi, %esi
               	addq	$0x8, %rax
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rdx), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	-0x38(%rbp), %rax
               	leaq	0x8(%rax), %rdx
               	movq	%rsi, %rax
               	cmpl	%ecx, %esi
               	jge	<addr>
               	imulq	$0xa, %rax, %rax
               	movq	%rdx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x28, %r10
               	jae	<addr>
               	addq	%cs:0x10(%r11), %r10
               	addl	$0x10, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rdi
               	movslq	0x4(%rdi), %rdi
               	addq	%rdi, %rax
               	incl	%esi
               	cmpl	%ecx, %esi
               	jl	<addr>
               	xorl	%edx, %edx
               	leaq	-0x38(%rbp), %rsi
               	addq	$0x8, %rsi
               	cmpl	%ecx, %edx
               	jge	<addr>
               	imulq	$0xa, %rax, %rax
               	leaq	-0x10(%rbp), %rdi
               	movq	%rsi, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x28, %r10
               	ja	<addr>
               	movl	0x4(%r11), %r10d
               	cmpq	$0xa0, %r10
               	ja	<addr>
               	pushq	%rax
               	movl	0x4(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, (%rdi)
               	addl	$0x10, 0x4(%r11)
               	movl	(%r11), %r10d
               	addq	0x10(%r11), %r10
               	movq	(%r10), %r10
               	movq	%r10, 0x8(%rdi)
               	addl	$0x8, (%r11)
               	movq	%rdi, %r10
               	popq	%rax
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rdi
               	movsd	(%rdi), %xmm0
               	cvttsd2si	%xmm0, %rdi
               	addq	%rdi, %rax
               	incl	%edx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	leaq	-0x38(%rbp), %rcx
               	addq	$0x8, %rcx
               	cmpq	$0x1, -0x38(%rbp)
               	jne	<addr>
               	cmpq	$0x2, -0x18(%rbp)
               	jne	<addr>
               	movups	0x10(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	popq	%rsi
               	popq	%rdi
               	leave
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>

<give>:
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
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xd0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movl	-0xd0(%rbp), %ecx
               	subq	$0x20, %rsp
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	addq	$0x20, %rsp
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<same>:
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
               	leaq	-0xd0(%rbp), %rcx
               	movl	$0x18, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xe0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x30(%rbp), %rcx
               	pushq	%rdx
               	movq	(%rcx), %rdx
               	movq	%rdx, (%rax)
               	movq	0x8(%rcx), %rdx
               	movq	%rdx, 0x8(%rax)
               	movq	0x10(%rcx), %rdx
               	movq	%rdx, 0x10(%rax)
               	popq	%rdx
               	movq	-0xe0(%rbp), %rdi
               	movslq	-0xd8(%rbp), %rsi
               	movq	-0xd0(%rbp), %rdx
               	leaq	-0x30(%rbp), %rcx
               	callq	<addr>
               	movslq	%eax, %rax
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
               	cmpl	$0x7, (%rcx)
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%edx, %edx
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	cmpq	$0xb0, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x10, 0x4(%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	movsd	(%rcx), %xmm0
               	ucomisd	<rip>, %xmm0
               	sete	%dl
               	movzbq	%dl, %rdx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rdx
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x28, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x10, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x10, 0x8(%r11)
               	movq	%r10, %rcx
               	cmpl	$0x3, (%rcx)
               	je	<addr>
               	xorl	%esi, %esi
               	xorl	%ecx, %ecx
               	testq	%rsi, %rsi
               	je	<addr>
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movq	0x8(%r11), %r10
               	addq	$0x28, 0x8(%r11)
               	movq	%r10, %rcx
               	cmpq	$0x4, (%rcx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	andq	%rdx, %rcx
               	leaq	-0x18(%rbp), %rdx
               	leaq	-0x30(%rbp), %rdx
               	movq	$-0x1, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rax, %rdx
               	movq	%rdx, %rax
               	leave
               	retq
               	cmpq	$0x5, 0x8(%rcx)
               	jne	<addr>
               	cmpq	$0x6, 0x10(%rcx)
               	jne	<addr>
               	cmpq	$0x7, 0x18(%rcx)
               	jne	<addr>
               	cmpq	$0x8, 0x20(%rcx)
               	jne	<addr>
               	movl	$0x1, %ecx
               	jmp	<addr>
               	cmpl	$0x4, 0x4(%rcx)
               	jne	<addr>
               	cmpl	$0x5, 0x8(%rcx)
               	jne	<addr>
               	movl	$0x1, %esi
               	jmp	<addr>

<main>:
               	subq	$0x3f8, %rsp            # imm = 0x3F8
               	subq	$0x90, %rsp
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movq	$0xb, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	movq	$0x15, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	$0x1f, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	movl	$0x1, %edx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movq	$0xc0b, 0x20(%rsp)      # imm = 0xC0B
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	movq	$0x1615, 0x38(%rsp)     # imm = 0x1615
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	$0x201f, 0x50(%rsp)     # imm = 0x201F
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	movl	$0x201, %edx            # imm = 0x201
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x2, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movw	$0x201, 0x90(%rsp)      # imm = 0x201
               	movb	$0x3, 0x92(%rsp)
               	movw	$0xc0b, 0xa0(%rsp)      # imm = 0xC0B
               	movb	$0xd, 0xa2(%rsp)
               	movw	$0x1615, 0xb0(%rsp)     # imm = 0x1615
               	movb	$0x17, 0xb2(%rsp)
               	movw	$0x201f, 0xc0(%rsp)     # imm = 0x201F
               	movb	$0x21, 0xc2(%rsp)
               	leaq	0xa0(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0xb0(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	leaq	0x90(%rsp), %rdx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x3, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movq	$0xc000b, 0x20(%rsp)    # imm = 0xC000B
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	movq	$0x160015, 0x38(%rsp)   # imm = 0x160015
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	$0x20001f, 0x50(%rsp)   # imm = 0x20001F
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	movl	$0x20001, %edx          # imm = 0x20001
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x4, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movabsq	$0xc0000000b, %r10      # imm = 0xC0000000B
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	movabsq	$0x1600000015, %r10     # imm = 0x1600000015
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	movabsq	$0x200000001f, %r10     # imm = 0x200000001F
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	movabsq	$0x200000001, %rdx      # imm = 0x200000001
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x5, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, 0xd0(%rsp)
               	movl	$0x3, 0xd8(%rsp)
               	movabsq	$0xc0000000b, %rax      # imm = 0xC0000000B
               	movq	%rax, 0xe0(%rsp)
               	movl	$0xd, 0xe8(%rsp)
               	movabsq	$0x1600000015, %rax     # imm = 0x1600000015
               	movq	%rax, 0xf0(%rsp)
               	movl	$0x17, 0xf8(%rsp)
               	movabsq	$0x200000001f, %rax     # imm = 0x200000001F
               	movq	%rax, 0x100(%rsp)
               	movl	$0x21, 0x108(%rsp)
               	leaq	0xe0(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0xf0(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x100(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	leaq	0xd0(%rsp), %rdx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x6, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movq	$0x1, 0x110(%rsp)
               	movq	$0x2, 0x118(%rsp)
               	movq	$0xb, 0x120(%rsp)
               	movq	$0xc, 0x128(%rsp)
               	movq	$0x15, 0x130(%rsp)
               	movq	$0x16, 0x138(%rsp)
               	movq	$0x1f, 0x140(%rsp)
               	movq	$0x20, 0x148(%rsp)
               	leaq	0x120(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0x130(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x140(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	leaq	0x110(%rsp), %rdx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x7, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movq	$0x1, 0x150(%rsp)
               	movq	$0x2, 0x158(%rsp)
               	movq	$0x3, 0x160(%rsp)
               	movq	$0x4, 0x168(%rsp)
               	movq	$0x5, 0x170(%rsp)
               	movq	$0xb, 0x180(%rsp)
               	movq	$0xc, 0x188(%rsp)
               	movq	$0xd, 0x190(%rsp)
               	movq	$0xe, 0x198(%rsp)
               	movq	$0xf, 0x1a0(%rsp)
               	movq	$0x15, 0x1b0(%rsp)
               	movq	$0x16, 0x1b8(%rsp)
               	movq	$0x17, 0x1c0(%rsp)
               	movq	$0x18, 0x1c8(%rsp)
               	movq	$0x19, 0x1d0(%rsp)
               	movq	$0x1f, 0x1e0(%rsp)
               	movq	$0x20, 0x1e8(%rsp)
               	movq	$0x21, 0x1f0(%rsp)
               	movq	$0x22, 0x1f8(%rsp)
               	movq	$0x23, 0x200(%rsp)
               	leaq	0x180(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0x1b0(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x1e0(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	leaq	0x150(%rsp), %rdx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x8, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	movsd	<rip>, %xmm3
               	movabsq	$0x4026000000000000, %rdx # imm = 0x4026000000000000
               	movabsq	$0x4028000000000000, %rsi # imm = 0x4028000000000000
               	movsd	<rip>, %xmm0
               	movabsq	$0x4035000000000000, %rdi # imm = 0x4035000000000000
               	movabsq	$0x4036000000000000, %r8 # imm = 0x4036000000000000
               	movsd	<rip>, %xmm1
               	movabsq	$0x403f000000000000, %r9 # imm = 0x403F000000000000
               	movabsq	$0x4040000000000000, %r10 # imm = 0x4040000000000000
               	movsd	<rip>, %xmm2
               	movq	%rax, 0x210(%rsp)
               	movq	%rcx, 0x218(%rsp)
               	movq	%rdx, 0x220(%rsp)
               	movq	%rsi, 0x228(%rsp)
               	movq	%rdi, 0x230(%rsp)
               	movq	%r8, 0x238(%rsp)
               	movq	%r9, 0x240(%rsp)
               	movq	%r10, 0x248(%rsp)
               	leaq	0x220(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0x230(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x240(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	leaq	0x210(%rsp), %rdx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x9, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movsd	<rip>, %xmm3
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
               	movsd	<rip>, %xmm0
               	movabsq	$-0x7000000000000000, %rdx # imm = 0x9000000000000000
               	movsd	<rip>, %xmm1
               	movabsq	$-0x3000000000000000, %rsi # imm = 0xD000000000000000
               	movsd	<rip>, %xmm2
               	movq	%rax, 0x250(%rsp)
               	movq	$0x3ffd, 0x258(%rsp)    # imm = 0x3FFD
               	movq	%rcx, 0x260(%rsp)
               	movq	$0x3fff, 0x268(%rsp)    # imm = 0x3FFF
               	movq	%rdx, 0x270(%rsp)
               	movq	$0x4000, 0x278(%rsp)    # imm = 0x4000
               	movq	%rsi, 0x280(%rsp)
               	movq	$0x4000, 0x288(%rsp)    # imm = 0x4000
               	leaq	0x260(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	$0x65, 0x28(%rsp)
               	movq	%xmm0, %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0x270(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	$0x66, 0x40(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x280(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	$0x67, 0x58(%rsp)
               	movq	%xmm2, %r10
               	movq	%r10, 0x60(%rsp)
               	movl	$0x4, %ecx
               	leaq	0x250(%rsp), %rdx
               	movl	$0x64, %r8d
               	movq	%xmm3, %r9
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x14, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movabsq	$0x401a000000000000, %rax # imm = 0x401A000000000000
               	leaq	0x470(%rsp), %rcx
               	leaq	<rip>, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movabsq	$-0x6400000000000000, %rcx # imm = 0x9C00000000000000
               	movabsq	$0x4026000000000000, %rdx # imm = 0x4026000000000000
               	movabsq	$0x4028000000000000, %rsi # imm = 0x4028000000000000
               	movw	$0x201, 0x290(%rsp)     # imm = 0x201
               	movb	$0x3, 0x292(%rsp)
               	movq	$0x3, 0x2a0(%rsp)
               	movq	$0x4, 0x2a8(%rsp)
               	movq	$0x5, 0x2b0(%rsp)
               	movq	$0x6, 0x2b8(%rsp)
               	movq	$0x7, 0x2c0(%rsp)
               	movq	%rax, 0x2d0(%rsp)
               	movq	$0x7, 0x2d8(%rsp)
               	movabsq	$0x900000008, %rax      # imm = 0x900000008
               	movq	%rax, 0x2e0(%rsp)
               	movl	$0xa, 0x2e8(%rsp)
               	movq	%rcx, 0x2f0(%rsp)
               	movq	$0x4002, 0x2f8(%rsp)    # imm = 0x4002
               	movq	%rdx, 0x300(%rsp)
               	movq	%rsi, 0x308(%rsp)
               	movq	$0xc, 0x310(%rsp)
               	movq	$0xd, 0x318(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x20(%rsp)
               	leaq	0x2a0(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movabsq	$0x10000000000, %r10    # imm = 0x10000000000
               	movq	%r10, 0x30(%rsp)
               	movq	$0x5, 0x38(%rsp)
               	leaq	0x2d0(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	leaq	0x2e0(%rsp), %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x2f0(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movabsq	$0xb0000000a, %r10      # imm = 0xB0000000A
               	movq	%r10, 0x58(%rsp)
               	leaq	0x300(%rsp), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	0x310(%rsp), %r10
               	movq	%r10, 0x68(%rsp)
               	leaq	<rip>, %r10
               	movq	%r10, 0x70(%rsp)
               	movq	$0xe0d, 0x78(%rsp)      # imm = 0xE0D
               	movq	$0xf000e, 0x80(%rsp)    # imm = 0xF000E
               	movl	$0x9, %edx
               	leaq	<rip>, %r8
               	leaq	0x290(%rsp), %r9
               	movq	%xmm0, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x15, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movl	$0x3, %ecx
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, 0x320(%rsp)
               	movl	%ecx, 0x328(%rsp)
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movq	%rax, 0x330(%rsp)
               	movl	$0x5, 0x338(%rsp)
               	movabsq	$0x600000005, %rax      # imm = 0x600000005
               	movq	%rax, 0x340(%rsp)
               	movl	$0x7, 0x348(%rsp)
               	leaq	0x320(%rsp), %rdx
               	leaq	0x330(%rsp), %r8
               	leaq	0x340(%rsp), %r9
               	callq	<addr>
               	cmpq	$0x5737e, %rax          # imm = 0x5737E
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	leaq	0x3e8(%rsp), %rsi
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, 0x3e8(%rsp)
               	movl	$0x3, 0x3f0(%rsp)
               	leaq	0x410(%rsp), %rcx
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movq	%rax, 0x410(%rsp)
               	movl	$0x5, 0x418(%rsp)
               	leaq	0x470(%rsp), %rax
               	leaq	0x438(%rsp), %r9
               	movabsq	$0x401a000000000000, %rdx # imm = 0x401A000000000000
               	movq	%rdx, 0x438(%rsp)
               	movq	$0x7, 0x440(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	$0x2, %edi
               	movl	0x8(%rsi), %edx
               	movq	(%rsi), %rsi
               	movl	0x8(%rcx), %r8d
               	movq	(%rcx), %rcx
               	movsd	(%r9), %xmm0
               	movq	0x8(%r9), %r9
               	movb	$0x1, %al
               	callq	<addr>
               	cmpq	$0x9a4, %rax            # imm = 0x9A4
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	movsd	<rip>, %xmm0
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movq	%rax, 0x3e8(%rsp)
               	movl	$0x5, 0x3f0(%rsp)
               	leaq	0x3e8(%rsp), %r8
               	leaq	0x3f8(%rsp), %rax
               	movq	$0x4, 0x420(%rsp)
               	movq	$0x5, 0x428(%rsp)
               	movq	$0x6, 0x430(%rsp)
               	movq	$0x7, 0x438(%rsp)
               	movq	$0x8, 0x440(%rsp)
               	leaq	0x420(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	0x20(%rcx), %r10
               	movq	%r10, 0x20(%rax)
               	leaq	0x3f8(%rsp), %rax
               	movq	%rax, %r10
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
               	leaq	0x460(%rsp), %rdi
               	movl	$0x10, %esi
               	leaq	<rip>, %rdx
               	movl	$0x7, %ecx
               	movl	0x8(%r8), %r9d
               	movq	(%r8), %r8
               	movb	$0x1, %al
               	callq	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x19, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	leaq	0x460(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x458(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movabsq	$-0x6400000000000000, %rax # imm = 0x9C00000000000000
               	movabsq	$0x4026000000000000, %rcx # imm = 0x4026000000000000
               	movabsq	$0x4028000000000000, %rdx # imm = 0x4028000000000000
               	movq	0x458(%rsp), %rsi
               	movw	$0x201, 0x350(%rsp)     # imm = 0x201
               	movb	$0x3, 0x352(%rsp)
               	movq	$0x3, 0x360(%rsp)
               	movq	$0x4, 0x368(%rsp)
               	movq	$0x5, 0x370(%rsp)
               	movq	$0x6, 0x378(%rsp)
               	movq	$0x7, 0x380(%rsp)
               	movabsq	$0x401a000000000000, %rdi # imm = 0x401A000000000000
               	movq	%rdi, 0x390(%rsp)
               	movq	$0x7, 0x398(%rsp)
               	movabsq	$0x900000008, %rdi      # imm = 0x900000008
               	movq	%rdi, 0x3a0(%rsp)
               	movl	$0xa, 0x3a8(%rsp)
               	movq	%rax, 0x3b0(%rsp)
               	movq	$0x4002, 0x3b8(%rsp)    # imm = 0x4002
               	movq	%rcx, 0x3c0(%rsp)
               	movq	%rdx, 0x3c8(%rsp)
               	movq	$0xc, 0x3d0(%rsp)
               	movq	$0xd, 0x3d8(%rsp)
               	movq	%xmm1, %r10
               	movq	%r10, 0x20(%rsp)
               	leaq	0x360(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movabsq	$0x10000000000, %r10    # imm = 0x10000000000
               	movq	%r10, 0x30(%rsp)
               	movq	$0x5, 0x38(%rsp)
               	leaq	0x390(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	leaq	0x3a0(%rsp), %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x3b0(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	movabsq	$0xb0000000a, %r10      # imm = 0xB0000000A
               	movq	%r10, 0x58(%rsp)
               	leaq	0x3c0(%rsp), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	0x3d0(%rsp), %r10
               	movq	%r10, 0x68(%rsp)
               	leaq	<rip>, %r10
               	movq	%r10, 0x70(%rsp)
               	movq	$0xe0d, 0x78(%rsp)      # imm = 0xE0D
               	movq	$0xf000e, 0x80(%rsp)    # imm = 0xF000E
               	movl	$0x9, %edx
               	leaq	<rip>, %r8
               	leaq	0x350(%rsp), %r9
               	movq	%xmm0, %rcx
               	callq	*%rsi
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x18, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
               	xorl	%eax, %eax
               	addq	$0x90, %rsp
               	addq	$0x3f8, %rsp            # imm = 0x3F8
               	retq
