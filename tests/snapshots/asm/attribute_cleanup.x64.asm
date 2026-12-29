
attribute_cleanup.x64:	file format elf64-x86-64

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
               	xorl	%ecx, %ecx
               	movl	$0x3, %edi
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x1, <rip> # <addr>
               	movl	%edi, (%rdx,%rcx,4)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %eax
               	movl	%eax, <rip> # <addr>
               	movl	$0x2, (%rdx,%rsi,4)
               	movl	$0x1, %eax
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movl	%eax, (%rdx,%rsi,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	retq
               	movl	%ecx, <rip> # <addr>
               	movl	%ecx, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x2bc, (%rdx,%rax,4)   # imm = 0x2BC
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2bc, <rip> # imm = 0x2BC
                                                # <addr>
               	je	<addr>
               	movq	%rdi, %rax
               	retq
               	movl	%ecx, <rip> # <addr>
               	jmp	<addr>
               	incl	%ecx
               	cmpl	$0x3, %ecx
               	jge	<addr>
               	nopl	(%rax)
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%ecx, (%rdx,%rax,4)
               	jmp	<addr>
               	cmpl	$0x2, %ecx
               	je	<addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%ecx, (%rdx,%rax,4)
               	jmp	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%ecx, (%rdx,%rax,4)
               	leaq	<rip>, %rcx # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movl	$0x32, (%rcx,%rax,4)
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x32, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, <rip> # <addr>
               	movl	$0xc, (%rcx,%rax,4)
               	movl	$0xb, %edx
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %edi
               	movl	%edi, <rip> # <addr>
               	movl	%edx, (%rcx,%rsi,4)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %edi
               	movl	%edi, <rip> # <addr>
               	movl	$0xa, (%rcx,%rsi,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0xc, (%rcx,%rax,4)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %edi
               	movl	%edi, <rip> # <addr>
               	movl	%edx, (%rcx,%rsi,4)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %edi
               	movl	%edi, <rip> # <addr>
               	movl	$0xa, (%rcx,%rsi,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x29, (%rcx,%rax,4)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %edi
               	movl	%edi, <rip> # <addr>
               	movl	$0x28, (%rcx,%rsi,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x29, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x28, <rip> # <addr>
               	je	<addr>
               	movq	%rdx, %rax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x29, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x28, (%rcx,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x29, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x28, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x15, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x14, (%rcx,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x15, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x15, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x14, (%rcx,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x15, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	retq
