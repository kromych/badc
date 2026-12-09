
sizeof_pointer_to_array_subscript.x64:	file format elf64-x86-64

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
               	pushq	%rbx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x3e903e8, <rip> # imm = 0x3E903E8
                                                # <addr>
               	movl	$0x3eb03ea, <rip> # imm = 0x3EB03EA
                                                # <addr>
               	movl	$0x3ed03ec, <rip> # imm = 0x3ED03EC
                                                # <addr>
               	movl	$0x3ef03ee, <rip> # imm = 0x3EF03EE
                                                # <addr>
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x300000002, %rax      # imm = 0x300000002
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x6400000004, %rax     # imm = 0x6400000004
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x6600000065, %rax     # imm = 0x6600000065
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x6800000067, %rax     # imm = 0x6800000067
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xc9000000c8, %rax     # imm = 0xC9000000C8
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xcb000000ca, %rax     # imm = 0xCB000000CA
               	movq	%rax, <rip> # <addr>
               	movl	$0xcc, <rip> # <addr>
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	imulq	$0x14, %rax, %rdx
               	addq	%rcx, %rdx
               	movl	(%rdx), %r8d
               	imull	$0x64, %eax, %esi
               	cmpl	%esi, %r8d
               	jne	<addr>
               	movl	$0x1, %r11d
               	movl	0x4(%rdx), %r8d
               	leal	0x1(%rsi), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x2, %r8d
               	movl	0x8(%rdx), %edx
               	addl	$0x2, %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	movl	$0x3, %r11d
               	imulq	$0x14, %rax, %rdx
               	addq	%rcx, %rdx
               	movl	0xc(%rdx), %r8d
               	imull	$0x64, %eax, %esi
               	leal	0x3(%rsi), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x4, %r8d
               	movl	0x10(%rdx), %edx
               	addl	$0x4, %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	imulq	$0x14, %rax, %rdx
               	addq	%rcx, %rdx
               	movl	(%rdx), %r8d
               	imull	$0x64, %eax, %esi
               	cmpl	%esi, %r8d
               	jne	<addr>
               	movl	$0x1, %r11d
               	movl	0x4(%rdx), %r8d
               	leal	0x1(%rsi), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x2, %r8d
               	movl	0x8(%rdx), %edx
               	addl	$0x2, %esi
               	nopl	(%rax)
               	cmpl	%esi, %edx
               	jne	<addr>
               	movl	$0x3, %r11d
               	imulq	$0x14, %rax, %rdx
               	addq	%rcx, %rdx
               	movl	0xc(%rdx), %r8d
               	imull	$0x64, %eax, %esi
               	leal	0x3(%rsi), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x4, %r8d
               	movl	0x10(%rdx), %edx
               	addl	$0x4, %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	imulq	$0xc, %rcx, %rax
               	movb	%al, (%r10,%rax)
               	leaq	(%r10,%rax), %rdx
               	leal	0x1(%rax), %esi
               	movb	%sil, 0x1(%rdx)
               	leal	0x2(%rax), %esi
               	movb	%sil, 0x2(%rdx)
               	leal	0x3(%rax), %esi
               	movb	%sil, 0x3(%rdx)
               	leal	0x4(%rax), %esi
               	movb	%sil, 0x4(%rdx)
               	leal	0x1(%rsi), %edi
               	movb	%dil, 0x5(%rdx)
               	addq	%r10, %rax
               	leal	0x2(%rsi), %edx
               	movb	%dl, 0x6(%rax)
               	imulq	$0xc, %rcx, %rdx
               	leaq	(%r10,%rdx), %rax
               	leal	0x4(%rdx), %esi
               	addl	$0x3, %esi
               	movb	%sil, 0x7(%rax)
               	leal	0x8(%rdx), %esi
               	movb	%sil, 0x8(%rax)
               	leal	0x1(%rsi), %edi
               	movb	%dil, 0x9(%rax)
               	addl	$0x2, %esi
               	movb	%sil, 0xa(%rax)
               	addl	$0x8, %edx
               	addl	$0x3, %edx
               	movb	%dl, 0xb(%rax)
               	incq	%rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	xorl	%r11d, %r11d
               	xorl	%r8d, %r8d
               	imulq	$0xc, %r11, %rsi
               	leaq	(%r10,%rsi), %rcx
               	movq	%r8, %rax
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	movsbq	(%rcx,%rdx), %r9
               	leal	(%rsi,%rdx), %edi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %r9d
               	jne	<addr>
               	movl	$0x1, %r9d
               	addq	%rcx, %rdx
               	movsbq	0x1(%rdx), %rdx
               	incl	%edi
               	nopl	(%rax)
               	cmpl	%edi, %edx
               	jne	<addr>
               	movl	$0x2, %ebx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%rcx,%rdx), %rdi
               	movsbq	0x2(%rdi), %rdi
               	leal	(%rsi,%rdx), %r9d
               	addl	$0x2, %r9d
               	cmpl	%r9d, %edi
               	jne	<addr>
               	movl	$0x3, %r9d
               	leaq	(%rcx,%rdx), %rdi
               	movsbq	0x3(%rdi), %rdi
               	addl	%esi, %edx
               	addl	$0x3, %edx
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	incq	%r11
               	nopl	(%rax)
               	cmpl	$0x2, %r11d
               	jl	<addr>
               	xorl	%r11d, %r11d
               	xorl	%r8d, %r8d
               	imulq	$0xc, %r11, %rsi
               	leaq	(%r10,%rsi), %rcx
               	movq	%r8, %rax
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	movsbq	(%rcx,%rdx), %r9
               	leal	(%rsi,%rdx), %edi
               	cmpl	%edi, %r9d
               	jne	<addr>
               	movl	$0x1, %r9d
               	addq	%rcx, %rdx
               	movsbq	0x1(%rdx), %rdx
               	incl	%edi
               	cmpl	%edi, %edx
               	jne	<addr>
               	movl	$0x2, %ebx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%rcx,%rdx), %rdi
               	movsbq	0x2(%rdi), %rdi
               	leal	(%rsi,%rdx), %r9d
               	addl	$0x2, %r9d
               	cmpl	%r9d, %edi
               	jne	<addr>
               	movl	$0x3, %r9d
               	leaq	(%rcx,%rdx), %rdi
               	movsbq	0x3(%rdi), %rdi
               	addl	%esi, %edx
               	addl	$0x3, %edx
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	incq	%r11
               	cmpl	$0x2, %r11d
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	movq	%r9, %r8
               	imull	$0xc, %r11d, %ecx
               	addl	$0x6e, %ecx
               	shll	$0x2, %eax
               	addl	%ecx, %eax
               	addl	%r8d, %eax
               	popq	%rbx
               	retq
               	movq	%rbx, %r8
               	jmp	<addr>
               	movq	%r9, %r8
               	jmp	<addr>
               	movq	%r9, %r8
               	imull	$0xc, %r11d, %ecx
               	addl	$0x50, %ecx
               	shll	$0x2, %eax
               	addl	%ecx, %eax
               	addl	%r8d, %eax
               	popq	%rbx
               	retq
               	movq	%rbx, %r8
               	jmp	<addr>
               	movq	%r9, %r8
               	jmp	<addr>
               	movq	%r8, %rdi
               	leal	(%rax,%rax,4), %eax
               	addl	$0x3c, %eax
               	addl	%edi, %eax
               	popq	%rbx
               	retq
               	movq	%r11, %rdi
               	jmp	<addr>
               	movq	%r8, %rdi
               	jmp	<addr>
               	movq	%r11, %rdi
               	jmp	<addr>
               	movq	%r8, %rdi
               	leal	(%rax,%rax,4), %eax
               	addl	$0x28, %eax
               	addl	%edi, %eax
               	popq	%rbx
               	retq
               	movq	%r11, %rdi
               	jmp	<addr>
               	movq	%r8, %rdi
               	jmp	<addr>
               	movq	%r11, %rdi
               	jmp	<addr>
