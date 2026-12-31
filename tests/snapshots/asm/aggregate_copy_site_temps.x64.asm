
aggregate_copy_site_temps.x64:	file format elf64-x86-64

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
               	subq	$0xc8, %rsp
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x80(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movl	$0x4, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x28(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x29(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2a(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2b(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x18, %eax
               	jb	<addr>
               	leaq	0x68(%rsp), %rax
               	leaq	0x28(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	movq	0x28(%rsp), %rax
               	movq	0x38(%rsp), %rcx
               	leaq	(%rax,%rcx), %rdx
               	addq	%rcx, %rax
               	cmpq	%rax, %rdx
               	jne	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0x28(%rsp,%rax), %rsi
               	movzbq	0x68(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x18, %eax
               	jb	<addr>
               	movl	$0x5, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x18(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x19(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1a(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1b(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jb	<addr>
               	leaq	0x58(%rsp), %rax
               	leaq	0x18(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	0x20(%rcx), %r10
               	movq	%r10, 0x20(%rax)
               	xorl	%eax, %eax
               	movzbq	0x18(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jb	<addr>
               	movl	$0x6, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x18(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x19(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1a(%rsp,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1b(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jb	<addr>
               	leaq	%cs:0x58(%rsp), %rcx
               	leaq	0x18(%rsp), %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rdx), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rdx), %r10
               	movq	%r10, 0x20(%rcx)
               	xorl	%eax, %eax
               	movzbq	0x18(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jb	<addr>
               	leaq	0x8(%rsp), %rax
               	movw	$0x4e6c, 0x8(%rsp)      # imm = 0x4E6C
               	movw	$0x9274, 0xa(%rsp)      # imm = 0x9274
               	movw	$0x2513, 0xc(%rsp)      # imm = 0x2513
               	movw	$0x2e22, 0xe(%rsp)      # imm = 0x2E22
               	movw	$0xa131, 0x10(%rsp)     # imm = 0xA131
               	movw	$0x13cd, 0x12(%rsp)     # imm = 0x13CD
               	movw	$0x12be, 0x14(%rsp)     # imm = 0x12BE
               	movw	$0x42ed, 0x16(%rsp)     # imm = 0x42ED
               	leaq	0x80(%rsp), %rcx
               	addq	$0x20, %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rax)
               	movzbq	0x8(%rsp), %rax
               	movzbq	0xa0(%rsp), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0xc8, %rsp
               	retq
               	movzbq	0x9(%rsp), %rax
               	movzbq	0xa1(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0xa(%rsp), %rax
               	movzbq	0xa2(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0xb(%rsp), %rax
               	movzbq	0xa3(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0xc(%rsp), %rax
               	movzbq	0xa4(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0xd(%rsp), %rax
               	movzbq	0xa5(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0xe(%rsp), %rax
               	movzbq	0xa6(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0xf(%rsp), %rax
               	movzbq	0xa7(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x10(%rsp), %rax
               	movzbq	0xa8(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x11(%rsp), %rax
               	movzbq	0xa9(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x12(%rsp), %rax
               	movzbq	0xaa(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x13(%rsp), %rax
               	movzbq	0xab(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x14(%rsp), %rax
               	movzbq	0xac(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x15(%rsp), %rax
               	movzbq	0xad(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x16(%rsp), %rax
               	movzbq	0xae(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movzbq	0x17(%rsp), %rax
               	movzbq	0xaf(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	$0x8, %ecx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x40(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x3e, %eax
               	jb	<addr>
               	leaq	0x80(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	leaq	0x1f(%rax), %rdx
               	leaq	0x1f(%rcx), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%rdx)
               	movl	0x18(%rax), %r10d
               	movl	%r10d, 0x18(%rdx)
               	movzwq	0x1c(%rax), %r10
               	movw	%r10w, 0x1c(%rdx)
               	movzbq	0x1e(%rax), %r10
               	movb	%r10b, 0x1e(%rdx)
               	movzbq	0x1e(%rax), %rax
               	movsbq	%al, %rax
               	addl	$0xaf, %eax
               	movsbq	0x7d(%rsp), %rcx
               	addl	$0xaf, %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	movzbq	0x5f(%rsp,%rax), %rsi
               	movzbq	0x9f(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x1f, %eax
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x9, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, (%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x208, %eax            # imm = 0x208
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rdx, %r11
               	movq	%rcx, %rax
               	leaq	0x200(%r11), %rdi
               	movups	(%r11), %xmm14
               	movups	%xmm14, (%rax)
               	addq	$0x10, %r11
               	addq	$0x10, %rax
               	cmpq	%rdi, %r11
               	jne	<addr>
               	movq	(%r11), %r10
               	movq	%r10, (%rax)
               	xorl	%eax, %eax
               	movzbq	(%rdx,%rax), %rsi
               	movzbq	(%rcx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x208, %eax            # imm = 0x208
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	$0xa, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, (%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20c, %eax            # imm = 0x20C
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rdx, %r11
               	movq	%rcx, %rax
               	leaq	0x200(%r11), %rdi
               	movups	(%r11), %xmm14
               	movups	%xmm14, (%rax)
               	addq	$0x10, %r11
               	addq	$0x10, %rax
               	cmpq	%rdi, %r11
               	jne	<addr>
               	movq	%cs:(%r11), %r10
               	movq	%r10, %cs:(%rax)
               	movl	0x8(%r11), %r10d
               	movl	%r10d, 0x8(%rax)
               	xorl	%eax, %eax
               	movzbq	(%rdx,%rax), %rsi
               	movzbq	(%rcx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20c, %eax            # imm = 0x20C
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	$0xb, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, (%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	jb	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x3e0(%rcx), %r11
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	addq	$0x10, %rcx
               	addq	$0x10, %rax
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movzbq	(%rcx,%rax), %rsi
               	movzbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	$0xc, %edx
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, (%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, %esi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x1008, %eax           # imm = 0x1008
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rdx, %r11
               	movq	%rcx, %rax
               	leaq	0x1000(%r11), %rdi
               	movups	(%r11), %xmm14
               	movups	%xmm14, (%rax)
               	addq	$0x10, %r11
               	addq	$0x10, %rax
               	cmpq	%rdi, %r11
               	jne	<addr>
               	movq	(%r11), %r10
               	movq	%r10, (%rax)
               	xorl	%eax, %eax
               	movzbq	(%rdx,%rax), %rsi
               	movzbq	(%rcx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x1008, %eax           # imm = 0x1008
               	jb	<addr>
               	xorl	%eax, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0xd, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0xc8, %rsp
               	retq
