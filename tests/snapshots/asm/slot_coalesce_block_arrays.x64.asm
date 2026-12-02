
slot_coalesce_block_arrays.x64:	file format elf64-x86-64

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

<tally>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpq	$0x8, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vzeroupper
               	leaq	(%rdi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movq	(%rdi,%rax,8), %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	vzeroupper
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<dispatch>:
               	subq	$0x208, %rsp            # imm = 0x208
               	movl	$0x3e8, %esi            # imm = 0x3E8
               	xorl	%eax, %eax
               	cmpl	$0x2, %edi
               	jl	<addr>
               	cmpl	$0x3, %edi
               	jl	<addr>
               	cmpl	$0x4, %edi
               	jl	<addr>
               	cmpl	%edx, %eax
               	jge	<addr>
               	leaq	(%rax,%rax,2), %rsi
               	movslq	%esi, %rsi
               	addq	$0x3e8, %rsi            # imm = 0x3E8
               	movq	%rsi, (%rsp,%rax,8)
               	incq	%rax
               	nop
               	cmpl	%edx, %eax
               	jl	<addr>
               	movq	%rdx, %rsi
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	movq	%rax, %rcx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	%rsi, %r8
               	xorq	%rcx, %r8
               	movq	%r8, (%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	%edx, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	(%rsp,%rcx,8), %rsi
               	addq	%rsi, %rax
               	incq	%rcx
               	cmpl	%edx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	movq	%rax, %rcx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	%rsi, %r8
               	subq	%rcx, %r8
               	movq	%r8, (%rsp,%rcx,8)
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	%edx, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	(%rsp,%rcx,8), %rsi
               	addq	%rsi, %rax
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	%edx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	cmpl	$0x1, %edi
               	jl	<addr>
               	movq	%rax, %rcx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	%rsi, %r8
               	imulq	%rcx, %r8
               	movq	%r8, (%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	%edx, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	(%rsp,%rcx,8), %rsi
               	addq	%rsi, %rax
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	%edx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	movq	%rax, %rcx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	leaq	0x3e8(%rcx), %rdi
               	movq	%rdi, (%rsp,%rcx,8)
               	incq	%rcx
               	nop
               	cmpl	%edx, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movq	(%rsp,%rcx,8), %rsi
               	addq	%rsi, %rax
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	%edx, %ecx
               	jl	<addr>
               	jmp	<addr>

<main>:
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	<rip>, %r12d # <addr>
               	movl	$0x3e8, %ebx            # imm = 0x3E8
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	movl	$0x1, %edi
               	callq	<addr>
               	addq	%rax, %r13
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	movl	$0x2, %edi
               	callq	<addr>
               	addq	%rax, %r13
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	movl	$0x3, %edi
               	callq	<addr>
               	addq	%rax, %r13
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	movl	$0x4, %edi
               	callq	<addr>
               	leaq	(%r13,%rax), %rdi
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	cmpl	%r12d, %eax
               	jge	<addr>
               	leaq	0x3e8(%rax), %rdx
               	movq	%rbx, %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rdx
               	movq	%rbx, %rsi
               	subq	%rax, %rsi
               	addq	%rsi, %rdx
               	movq	%rbx, %rsi
               	xorq	%rax, %rsi
               	addq	%rsi, %rdx
               	leaq	(%rax,%rax,2), %rsi
               	movslq	%esi, %rsi
               	addq	$0x3e8, %rsi            # imm = 0x3E8
               	addq	%rsi, %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	cmpl	%r12d, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpq	%rcx, %rdi
               	cmovneq	%rdx, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	retq
