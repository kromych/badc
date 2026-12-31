
tables_of_constants.x64:	file format elf64-x86-64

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

<by_index>:
               	movslq	%edi, %rdi
               	leaq	<rip>, %rax
               	movl	(%rax,%rdi,4), %eax
               	retq

<in_a_structure>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	cmpl	$0x1, %edi
               	jne	<addr>
               	leaq	<rip>, %rcx
               	imulq	$0x18, %rax, %rax
               	addq	%rcx, %rax
               	movslq	0x4(%rax), %rcx
               	xorps	%xmm14, %xmm14
               	cvtsi2sd	%rcx, %xmm14
               	movsd	%xmm14, 0x8(%rsp)
               	movsd	0x8(%rax), %xmm14
               	movsd	%xmm14, (%rsp)
               	movq	0x10(%rax), %rdi
               	callq	<addr>
               	xorps	%xmm0, %xmm0
               	movq	%rax, %r10
               	testq	%r10, %r10
               	js	<addr>
               	cvtsi2sd	%r10, %xmm0
               	jmp	<addr>
               	movq	%r10, %r11
               	shrq	%r11
               	andq	$0x1, %r10
               	orq	%r10, %r11
               	cvtsi2sd	%r11, %xmm0
               	addsd	%xmm0, %xmm0
               	movsd	0x8(%rsp), %xmm14
               	vfmadd231sd	(%rsp), %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %eax
               	cmpl	$0x2, %edi
               	je	<addr>
               	movl	$0x2, %eax
               	cmpl	$0x3, %edi
               	je	<addr>
               	movsd	<rip>, %xmm0
               	addq	$0x18, %rsp
               	retq

<of_a_copy>:
               	movslq	%edi, %rdi
               	leaq	<rip>, %rax
               	imulq	$0x64, (%rax,%rdi,8), %rax
               	addq	$0x6, %rax
               	retq

<with_a_choice>:
               	subq	$0x28, %rsp
               	movslq	%esi, %rsi
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	testl	%edi, %edi
               	cmoveq	%rcx, %rax
               	movl	(%rax,%rsi,4), %eax
               	addq	$0x28, %rsp
               	retq

<in_a_helper>:
               	leaq	<rip>, %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%rcx,%rcx,2), %ecx
               	addl	(%rdx,%rax,4), %ecx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<written>:
               	subq	$0x28, %rsp
               	movslq	%edi, %rdi
               	movslq	%esi, %rsi
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	addl	$0x64, 0x8(%rsp,%rdi,4)
               	movl	0x8(%rsp,%rsi,4), %eax
               	addq	$0x28, %rsp
               	retq

<on_one_way>:
               	subq	$0x28, %rsp
               	movslq	%edi, %rdi
               	movslq	%esi, %rsi
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	cmpl	$0x2, %edi
               	jle	<addr>
               	movl	$0x9, 0x8(%rsp,%rsi,4)
               	movl	0x8(%rsp,%rdi,4), %ecx
               	movl	%ecx, %eax
               	addl	0x8(%rsp,%rsi,4), %eax
               	addq	$0x28, %rsp
               	retq

<apart>:
               	subq	$0x28, %rsp
               	movq	%rdi, %rax
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdi)
               	nopl	(%rax,%rax)
               	cmpq	%rdi, %rax
               	jne	<addr>
               	movq	$-0x3e8, %rax           # imm = 0xFC18
               	addq	$0x28, %rsp
               	retq
               	testl	%esi, %esi
               	jne	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	%rsi, %rax
               	andq	$0x3, %rax
               	movl	0x10(%rsp,%rax,4), %r10d
               	movq	%r10, 0x8(%rsp)
               	decl	%esi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	addl	%r10d, %eax
               	addq	$0x28, %rsp
               	retq

<kept_for_later>:
               	subq	$0x28, %rsp
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	cmpq	%rax, <rip> # <addr>
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rax, <rip> # <addr>
               	testl	%edi, %edi
               	jne	<addr>
               	xorl	%eax, %eax
               	imull	$0x64, %ecx, %ecx
               	addl	%ecx, %eax
               	andq	$0x3, %rdi
               	addl	0x10(%rsp,%rdi,4), %eax
               	addq	$0x28, %rsp
               	retq
               	leal	-0x1(%rdi), %eax
               	movq	%rdi, 0x8(%rsp)
               	movq	%rcx, (%rsp)
               	movq	%rax, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rdi
               	movq	(%rsp), %rcx
               	jmp	<addr>

<two_at_once>:
               	subq	$0x28, %rsp
               	movslq	%edi, %rdi
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$-0x1, %rax
               	addq	$0x28, %rsp
               	retq
               	movl	(%rsp,%rdi,4), %eax
               	addl	0x10(%rsp,%rdi,4), %eax
               	jmp	<addr>

<main>:
               	subq	$0x28, %rsp
               	movl	$0x1, 0x8(%rsp)
               	movl	$0x2, 0x10(%rsp)
               	movl	$0x3, 0x18(%rsp)
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x2c, %eax
               	jne	<addr>
               	movl	0x8(%rsp), %eax
               	imull	$0x7, %eax, %edi
               	callq	<addr>
               	cmpl	$0x58, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x9, %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x8(%rsp), %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	cmpq	$0xce, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x8(%rsp), %edi
               	movl	0x10(%rsp), %esi
               	callq	<addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %esi
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpl	$0x1e, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x3c, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %edi
               	movl	0x10(%rsp), %esi
               	callq	<addr>
               	cmpl	$0x67, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %edi
               	movl	0x18(%rsp), %esi
               	callq	<addr>
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x8(%rsp), %edi
               	movl	0x10(%rsp), %esi
               	callq	<addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	0x18(%rsp), %edi
               	movl	0x18(%rsp), %esi
               	callq	<addr>
               	cmpl	$0x12, %eax
               	jne	<addr>
               	movl	0x8(%rsp), %esi
               	movl	$0x4, %edi
               	callq	<addr>
               	cmpl	$0xe, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x18(%rsp), %esi
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpl	$0x23, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x22, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
