
block_plan_edges.x64:	file format elf64-x86-64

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

<dispatch>:
               	movl	$0x5, %eax
               	leaq	<rip>, %rcx # <addr>
               	andq	$0x3, %rdi
               	jmpq	*(%rcx,%rdi,8)
               	movl	$0x6, %eax
               	retq
               	jmp	<addr>
               	movl	$0xa, %eax
               	jmp	<addr>

<main>:
               	pushq	%rax
               	xorl	%eax, %eax
               	movl	$0x1, %eax
               	cmpl	$0x1, %eax
               	jl	<addr>
               	movl	$0x1, %edx
               	movl	$0x2, %ecx
               	xorl	%eax, %eax
               	testq	%rax, %rax
               	movq	%rdx, %rsi
               	cmovneq	%rcx, %rsi
               	testq	%rax, %rax
               	cmovneq	%rdx, %rcx
               	incq	%rax
               	movq	%rsi, %rdx
               	cmpl	$0x2, %eax
               	jl	<addr>
               	leal	(%rdx,%rdx,2), %eax
               	addl	%ecx, %eax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edx
               	movl	$0x2, %ecx
               	xorl	%eax, %eax
               	testb	$0x1, %al
               	movq	%rdx, %rdi
               	cmovneq	%rcx, %rdi
               	cmovneq	%rdx, %rcx
               	incl	%eax
               	movq	%rdi, %rdx
               	cmpl	$0x4, %eax
               	jl	<addr>
               	leal	(%rdx,%rdx,2), %eax
               	addl	%ecx, %eax
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edx
               	movl	$0x2, %ecx
               	xorl	%eax, %eax
               	testb	$0x1, %al
               	movq	%rdx, %rdi
               	cmovneq	%rcx, %rdi
               	cmovneq	%rdx, %rcx
               	incl	%eax
               	movq	%rdi, %rdx
               	cmpl	$0x7, %eax
               	jl	<addr>
               	leal	(%rdx,%rdx,2), %eax
               	addl	%ecx, %eax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edx
               	movl	$0x2, %eax
               	movl	$0x3, %ecx
               	xorl	%esi, %esi
               	movq	%rdx, %rdi
               	movq	%rdx, %rsi
               	xchgq	%rdi, %rcx
               	xchgq	%rdi, %rax
               	cmpl	$0x1, %esi
               	jl	<addr>
               	imull	$0x64, %edi, %edx
               	imull	$0xa, %eax, %eax
               	addl	%edx, %eax
               	addl	%ecx, %eax
               	cmpl	$0xe7, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %ecx
               	movl	$0x2, %edx
               	movl	$0x3, %esi
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	imulq	$0x55555556, %rax, %rdi # imm = 0x55555556
               	shrq	$0x20, %rdi
               	leal	(%rdi,%rdi,2), %edi
               	movl	%eax, %r8d
               	subl	%edi, %r8d
               	testl	%r8d, %r8d
               	jne	<addr>
               	xchgq	%rdx, %rcx
               	xchgq	%rsi, %rdx
               	jmp	<addr>
               	imull	$0x64, %ecx, %eax
               	imull	$0xa, %edx, %ecx
               	addl	%ecx, %eax
               	addl	%esi, %eax
               	cmpl	$0x138, %eax            # imm = 0x138
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %r8d
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	xorl	%eax, %eax
               	movq	%r8, %rsi
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x7, %eax
               	jge	<addr>
               	imulq	$0x55555556, %rax, %rdi # imm = 0x55555556
               	shrq	$0x20, %rdi
               	leal	(%rdi,%rdi,2), %edi
               	movl	%eax, %r9d
               	subl	%edi, %r9d
               	testl	%r9d, %r9d
               	jne	<addr>
               	xchgq	%rcx, %rsi
               	xchgq	%rdx, %rcx
               	nop
               	jmp	<addr>
               	imull	$0x64, %esi, %eax
               	imull	$0xa, %ecx, %ecx
               	addl	%ecx, %eax
               	addl	%edx, %eax
               	cmpl	$0x7b, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	movabsq	$0x4000000000000000, %r11 # imm = 0x4000000000000000
               	movq	%r11, %xmm1
               	movq	%r8, %rax
               	nopl	(%rax)
               	cmpl	$0x1, %eax
               	jl	<addr>
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
                                                # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	movabsq	$0x4000000000000000, %r11 # imm = 0x4000000000000000
               	movq	%r11, %xmm1
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movapd	%xmm1, %xmm15
               	movapd	%xmm0, %xmm1
               	movapd	%xmm15, %xmm0
               	nop
               	jmp	<addr>
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
                                                # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	movabsq	$0x4000000000000000, %r11 # imm = 0x4000000000000000
               	movq	%r11, %xmm1
               	jmp	<addr>
               	incl	%eax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	movapd	%xmm1, %xmm15
               	movapd	%xmm0, %xmm1
               	movapd	%xmm15, %xmm0
               	jmp	<addr>
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
                                                # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	xorl	%edi, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x20, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x21, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x22, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x23, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	incl	%eax
               	cmpl	$0x9, %eax
               	jl	<addr>
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x24, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movzbq	(%rsi,%rax), %rdx
               	andl	$0x1, %edx
               	leaq	0x1(%rcx), %rdi
               	testl	%edx, %edx
               	cmovneq	%rdi, %rcx
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x8, %eax
               	jl	<addr>
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	$0x25, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movslq	(%rdx,%rax,4), %rsi
               	addq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	cmpq	$0x9, %rcx
               	je	<addr>
               	movl	$0x28, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0x29, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	incl	%eax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	movq	%rdx, %rsi
               	shlq	$0x2, %rsi
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %rdi
               	addq	%rdi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	incq	%rdx
               	cmpl	$0x3, %edx
               	jl	<addr>
               	cmpq	$0x42, %rcx
               	je	<addr>
               	movl	$0x2c, %eax
               	popq	%r11
               	retq
               	movl	$0xff, %eax
               	xorl	%ecx, %ecx
               	shrq	%rax
               	incl	%ecx
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x8, %ecx
               	je	<addr>
               	movl	$0x2d, %eax
               	popq	%r11
               	retq
               	movl	$0x2a, %eax
               	popq	%r11
               	retq
