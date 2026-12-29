
vector_comparisons_shifts_and_negation_in_whole_registers.x64:	file format elf64-x86-64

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
               	subq	$0x118, %rsp            # imm = 0x118
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x20(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	(%rax), %xmm0
               	movups	0x10(%rsp), %xmm1
               	vpcmpgtb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x70(%rsp), %rax
               	xorl	%edx, %edx
               	movq	$-0x1, %rdi
               	movl	$0xffffff, 0x70(%rsp)   # imm = 0xFFFFFF
               	movl	$0xffff00, 0x74(%rsp)   # imm = 0xFFFF00
               	movl	$0xff0000ff, 0x78(%rsp) # imm = 0xFF0000FF
               	movl	$0xffffffff, 0x7c(%rsp) # imm = 0xFFFFFFFF
               	leaq	0x40(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vpcmpgtb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x70(%rsp), %rax
               	movl	$0xffff0000, 0x70(%rsp) # imm = 0xFFFF0000
               	movl	$0xff00ffff, 0x74(%rsp) # imm = 0xFF00FFFF
               	movl	$0xffffff, 0x78(%rsp)   # imm = 0xFFFFFF
               	movl	$0xff0000, 0x7c(%rsp)   # imm = 0xFF0000
               	leaq	0x60(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vpcmpeqb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x70(%rsp)
               	movq	%rdx, %rax
               	movsbq	%cs:0x30(%rsp,%rax), %rsi
               	movsbq	0x20(%rsp,%rax), %r9
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	movsbq	0x10(%rsp,%rax), %r10
               	cmpl	%r9d, %r10d
               	cmovgeq	%rbp, %rbx
               	cmpl	%ebx, %esi
               	jne	<addr>
               	movsbq	0x40(%rsp,%rax), %r9
               	movsbq	0x20(%rsp,%rax), %r10
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	movsbq	0x10(%rsp,%rax), %rbp
               	cmpl	%r10d, %ebp
               	cmovgq	%rbx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movsbq	0x50(%rsp,%rax), %r9
               	movsbq	0x20(%rsp,%rax), %rsi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	movsbq	0x10(%rsp,%rax), %rbx
               	cmpl	%esi, %ebx
               	cmovleq	%r11, %r10
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	movsbq	%cs:0x60(%rsp,%rax), %r9
               	movsbq	0x20(%rsp,%rax), %r10
               	movq	$-0x1, %r11
               	movsbq	0x10(%rsp,%rax), %rbx
               	cmpl	%r10d, %ebx
               	cmovlq	%rdx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movsbq	0x70(%rsp,%rax), %r9
               	movsbq	0x20(%rsp,%rax), %rsi
               	movsbq	0x10(%rsp,%rax), %rcx
               	cmpl	%esi, %ecx
               	movq	%rdx, %rcx
               	cmoveq	%rdi, %rcx
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x80(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rsp), %xmm0
               	leaq	0x20(%rsp), %rax
               	leaq	0x90(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x20(%rsp), %xmm1
               	leaq	0x70(%rsp), %rax
               	xorl	%edx, %edx
               	movq	$-0x1, %rdi
               	movl	$0xff000000, 0x70(%rsp) # imm = 0xFF000000
               	movl	$0xff0000ff, 0x74(%rsp) # imm = 0xFF0000FF
               	movl	$0xff000000, 0x78(%rsp) # imm = 0xFF000000
               	movl	$0xff00ffff, 0x7c(%rsp) # imm = 0xFF00FFFF
               	leaq	0x30(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x70(%rsp), %rax
               	movl	$0xffff0000, 0x70(%rsp) # imm = 0xFFFF0000
               	movl	$0xff00ffff, 0x74(%rsp) # imm = 0xFF00FFFF
               	movl	$0xff0000ff, 0x78(%rsp) # imm = 0xFF0000FF
               	movl	$0xffffffff, 0x7c(%rsp) # imm = 0xFFFFFFFF
               	leaq	0x40(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x70(%rsp), %rax
               	movl	$0xffff, 0x70(%rsp)     # imm = 0xFFFF
               	movl	$0xff0000, 0x74(%rsp)   # imm = 0xFF0000
               	movl	$0xffff00, 0x78(%rsp)   # imm = 0xFFFF00
               	movl	$0x0, 0x7c(%rsp)
               	leaq	0x50(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x70(%rsp), %rax
               	movl	$0xffffff, 0x70(%rsp)   # imm = 0xFFFFFF
               	movl	$0xffff00, 0x74(%rsp)   # imm = 0xFFFF00
               	movl	$0xffffff, 0x78(%rsp)   # imm = 0xFFFFFF
               	movl	$0xff0000, 0x7c(%rsp)   # imm = 0xFF0000
               	leaq	0x60(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	vpcmpeqb	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movq	%rdx, %rax
               	movsbq	0x30(%rsp,%rax), %rsi
               	movzbq	0x90(%rsp,%rax), %r9
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	movzbq	0x80(%rsp,%rax), %r10
               	cmpl	%r9d, %r10d
               	cmovgeq	%rbp, %rbx
               	cmpl	%ebx, %esi
               	jne	<addr>
               	movsbq	0x40(%rsp,%rax), %r9
               	movzbq	0x90(%rsp,%rax), %r10
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	movzbq	0x80(%rsp,%rax), %rbp
               	cmpl	%r10d, %ebp
               	cmovgq	%rbx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movsbq	0x50(%rsp,%rax), %r9
               	movzbq	0x90(%rsp,%rax), %rsi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	movzbq	0x80(%rsp,%rax), %rbx
               	cmpl	%esi, %ebx
               	cmovleq	%r11, %r10
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	movsbq	0x60(%rsp,%rax), %r9
               	movzbq	0x90(%rsp,%rax), %r10
               	movq	$-0x1, %r11
               	movzbq	0x80(%rsp,%rax), %rbx
               	cmpl	%r10d, %ebx
               	cmovlq	%rdx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movsbq	0x70(%rsp,%rax), %r9
               	movzbq	0x90(%rsp,%rax), %rsi
               	movzbq	0x80(%rsp,%rax), %rcx
               	cmpl	%esi, %ecx
               	movq	%rdx, %rcx
               	cmoveq	%rdi, %rcx
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xd8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0xe0(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movsd	<rip>, %xmm1
               	movsd	0xd8(%rsp), %xmm2
               	vpcmpgtw	%xmm2, %xmm1, %xmm1
               	movsd	%xmm1, 0xf8(%rsp)
               	leaq	0x118(%rsp), %rdi
               	xorl	%edx, %edx
               	movq	$-0x1, %r8
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	movq	%rax, 0x118(%rsp)
               	leaq	0x100(%rsp), %rax
               	movq	(%rdi), %r10
               	movq	%r10, (%rax)
               	movsd	0xd8(%rsp), %xmm1
               	movsd	0xe0(%rsp), %xmm2
               	vpcmpgtw	%xmm2, %xmm1, %xmm1
               	movsd	%xmm1, 0x108(%rsp)
               	movq	$-0x10000, 0x118(%rsp)  # imm = 0xFFFF0000
               	leaq	0x110(%rsp), %rax
               	movq	(%rdi), %r10
               	movq	%r10, (%rax)
               	movsd	0xd8(%rsp), %xmm1
               	movsd	0xe0(%rsp), %xmm2
               	vpcmpeqw	%xmm2, %xmm1, %xmm1
               	movsd	%xmm1, 0x118(%rsp)
               	movq	%rdx, %rax
               	movswq	0xf8(%rsp,%rax,2), %rsi
               	movswq	0xe0(%rsp,%rax,2), %r9
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	movswq	0xd8(%rsp,%rax,2), %r10
               	cmpl	%r9d, %r10d
               	cmovgeq	%rbp, %rbx
               	cmpl	%ebx, %esi
               	jne	<addr>
               	movswq	0x100(%rsp,%rax,2), %r9
               	movswq	0xe0(%rsp,%rax,2), %r10
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	movswq	0xd8(%rsp,%rax,2), %rbp
               	cmpl	%r10d, %ebp
               	cmovgq	%rbx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movswq	0x108(%rsp,%rax,2), %r9
               	movswq	0xe0(%rsp,%rax,2), %rsi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	movswq	0xd8(%rsp,%rax,2), %rbx
               	cmpl	%esi, %ebx
               	cmovleq	%r11, %r10
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	movswq	%cs:0x110(%rsp,%rax,2), %r9
               	movswq	%cs:0xe0(%rsp,%rax,2), %r10
               	movq	$-0x1, %r11
               	movswq	0xd8(%rsp,%rax,2), %rbx
               	cmpl	%r10d, %ebx
               	cmovlq	%rdx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movswq	0x118(%rsp,%rax,2), %r9
               	movswq	0xe0(%rsp,%rax,2), %rsi
               	movswq	0xd8(%rsp,%rax,2), %rcx
               	cmpl	%esi, %ecx
               	movq	%rdx, %rcx
               	cmoveq	%r8, %rcx
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	leaq	0xd8(%rsp), %rax
               	leaq	0xe8(%rsp), %rcx
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	leaq	0xe0(%rsp), %rax
               	leaq	0xf0(%rsp), %rcx
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	leaq	0x118(%rsp), %rsi
               	xorl	%edx, %edx
               	movq	$-0x1, %r8
               	movabsq	$0xffff00000000, %rax   # imm = 0xFFFF00000000
               	movq	%rax, 0x118(%rsp)
               	leaq	0xf8(%rsp), %rax
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	movabsq	$0xffffffff0000, %rax   # imm = 0xFFFFFFFF0000
               	movq	%rax, 0x118(%rsp)
               	leaq	0x100(%rsp), %rax
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	movabsq	$-0xffffffff0001, %rax  # imm = 0xFFFF00000000FFFF
               	movq	%rax, 0x118(%rsp)
               	leaq	0x108(%rsp), %rax
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	movabsq	$-0xffff00000001, %rax  # imm = 0xFFFF0000FFFFFFFF
               	movq	%rax, 0x118(%rsp)
               	leaq	0x110(%rsp), %rax
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	movsd	0xe8(%rsp), %xmm1
               	movsd	0xf0(%rsp), %xmm2
               	vpcmpeqw	%xmm2, %xmm1, %xmm1
               	movsd	%xmm1, 0x118(%rsp)
               	movq	%rdx, %rax
               	movswq	0xf8(%rsp,%rax,2), %rdi
               	movzwq	0xf0(%rsp,%rax,2), %r9
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	movzwq	0xe8(%rsp,%rax,2), %r10
               	cmpl	%r9d, %r10d
               	cmovgeq	%rbp, %rbx
               	cmpl	%ebx, %edi
               	jne	<addr>
               	movswq	0x100(%rsp,%rax,2), %r9
               	movzwq	0xf0(%rsp,%rax,2), %r10
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	movzwq	0xe8(%rsp,%rax,2), %rbp
               	cmpl	%r10d, %ebp
               	cmovgq	%rbx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movswq	%cs:0x108(%rsp,%rax,2), %r9
               	movzwq	%cs:0xf0(%rsp,%rax,2), %rdi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	movzwq	0xe8(%rsp,%rax,2), %rbx
               	cmpl	%edi, %ebx
               	cmovleq	%r11, %r10
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	movswq	0x110(%rsp,%rax,2), %r9
               	movzwq	0xf0(%rsp,%rax,2), %r10
               	movq	$-0x1, %r11
               	movzwq	0xe8(%rsp,%rax,2), %rbx
               	cmpl	%r10d, %ebx
               	cmovlq	%rdx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movswq	%cs:0x118(%rsp,%rax,2), %r9
               	movzwq	0xf0(%rsp,%rax,2), %rdi
               	movzwq	0xe8(%rsp,%rax,2), %rcx
               	cmpl	%edi, %ecx
               	movq	%rdx, %rcx
               	cmoveq	%r8, %rcx
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xb0(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	(%rax), %xmm1
               	movups	0xa0(%rsp), %xmm2
               	vpcmpgtd	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	leaq	0x70(%rsp), %rax
               	xorl	%edx, %edx
               	movq	$-0x1, %rdi
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	movq	%rcx, 0x70(%rsp)
               	movq	$-0x1, 0x78(%rsp)
               	leaq	0x40(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xa0(%rsp), %xmm1
               	movups	0xb0(%rsp), %xmm2
               	vpcmpgtd	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x50(%rsp)
               	leaq	0x70(%rsp), %rax
               	movabsq	$-0x100000000, %rcx     # imm = 0xFFFFFFFF00000000
               	movq	%rcx, 0x70(%rsp)
               	movq	$-0x1, 0x78(%rsp)
               	leaq	0x60(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xa0(%rsp), %xmm1
               	movups	0xb0(%rsp), %xmm2
               	vpcmpeqd	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movq	%rdx, %rax
               	movl	0x30(%rsp,%rax,4), %esi
               	movl	0xb0(%rsp,%rax,4), %r9d
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	cmpl	%r9d, 0xa0(%rsp,%rax,4)
               	cmovgeq	%rbp, %rbx
               	cmpl	%ebx, %esi
               	jne	<addr>
               	movl	0x40(%rsp,%rax,4), %r9d
               	movl	0xb0(%rsp,%rax,4), %r10d
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	cmpl	%r10d, 0xa0(%rsp,%rax,4)
               	cmovgq	%rbx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movl	%cs:0x50(%rsp,%rax,4), %r9d
               	movl	%cs:0xb0(%rsp,%rax,4), %esi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	cmpl	%esi, 0xa0(%rsp,%rax,4)
               	cmovleq	%r11, %r10
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	movl	0x60(%rsp,%rax,4), %r9d
               	movl	0xb0(%rsp,%rax,4), %r10d
               	movq	$-0x1, %r11
               	cmpl	%r10d, 0xa0(%rsp,%rax,4)
               	cmovlq	%rdx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movl	0x70(%rsp,%rax,4), %r9d
               	movl	0xb0(%rsp,%rax,4), %esi
               	cmpl	%esi, 0xa0(%rsp,%rax,4)
               	movq	%rdx, %rcx
               	cmoveq	%rdi, %rcx
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	leaq	0xa0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xa0(%rsp), %xmm1
               	leaq	0xb0(%rsp), %rax
               	leaq	0x90(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xb0(%rsp), %xmm2
               	leaq	0x70(%rsp), %rax
               	xorl	%edx, %edx
               	movabsq	$-0x100000000, %rcx     # imm = 0xFFFFFFFF00000000
               	movq	$-0x1, %rdi
               	movq	%rcx, 0x70(%rsp)
               	movq	$0x0, 0x78(%rsp)
               	leaq	0x30(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x70(%rsp), %rax
               	movabsq	$-0x100000000, %rcx     # imm = 0xFFFFFFFF00000000
               	movq	%rcx, 0x70(%rsp)
               	movq	$-0x1, 0x78(%rsp)
               	leaq	0x40(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x70(%rsp), %rax
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	movq	%rcx, 0x70(%rsp)
               	movq	$0x0, 0x78(%rsp)
               	leaq	0x50(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x70(%rsp), %rax
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	movq	%rcx, 0x70(%rsp)
               	movq	$-0x1, 0x78(%rsp)
               	leaq	0x60(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	vpcmpeqd	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movq	%rdx, %rax
               	movl	0x30(%rsp,%rax,4), %esi
               	movl	0x90(%rsp,%rax,4), %r9d
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	cmpl	%r9d, 0x20(%rsp,%rax,4)
               	cmovaeq	%rbp, %rbx
               	cmpl	%ebx, %esi
               	jne	<addr>
               	movl	%cs:0x40(%rsp,%rax,4), %r9d
               	movl	0x90(%rsp,%rax,4), %r10d
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	cmpl	%r10d, 0x20(%rsp,%rax,4)
               	cmovaq	%rbx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movl	0x50(%rsp,%rax,4), %r9d
               	movl	0x90(%rsp,%rax,4), %esi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	cmpl	%esi, 0x20(%rsp,%rax,4)
               	cmovbeq	%r11, %r10
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	movl	0x60(%rsp,%rax,4), %r9d
               	movl	0x90(%rsp,%rax,4), %r10d
               	movq	$-0x1, %r11
               	cmpl	%r10d, 0x20(%rsp,%rax,4)
               	cmovbq	%rdx, %r11
               	cmpl	%r11d, %r9d
               	jne	<addr>
               	movl	0x70(%rsp,%rax,4), %r9d
               	movl	0x90(%rsp,%rax,4), %esi
               	cmpl	%esi, 0x20(%rsp,%rax,4)
               	movq	%rdx, %rcx
               	cmoveq	%rdi, %rcx
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	leaq	0xc0(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xb0(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	(%rax), %xmm1
               	movups	0xc0(%rsp), %xmm2
               	vpcmpgtq	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	leaq	0x70(%rsp), %rax
               	xorl	%edx, %edx
               	movq	$-0x1, %rsi
               	movq	%rsi, 0x70(%rsp)
               	movq	%rsi, 0x78(%rsp)
               	leaq	0x40(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xc0(%rsp), %xmm1
               	movups	0xb0(%rsp), %xmm2
               	vpcmpgtq	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x50(%rsp)
               	leaq	0x70(%rsp), %rax
               	movq	%rdx, 0x70(%rsp)
               	movq	%rsi, 0x78(%rsp)
               	leaq	0x60(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xc0(%rsp), %xmm1
               	movups	0xb0(%rsp), %xmm2
               	vpcmpeqq	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movq	%rdx, %rax
               	movq	0x30(%rsp,%rax,8), %rdi
               	movq	0xb0(%rsp,%rax,8), %r9
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	cmpq	%r9, 0xc0(%rsp,%rax,8)
               	cmovgeq	%rbp, %rbx
               	cmpq	%rbx, %rdi
               	jne	<addr>
               	movq	0x40(%rsp,%rax,8), %r9
               	movq	0xb0(%rsp,%rax,8), %r10
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	cmpq	%r10, 0xc0(%rsp,%rax,8)
               	cmovgq	%rbx, %r11
               	cmpq	%r11, %r9
               	jne	<addr>
               	movq	%cs:0x50(%rsp,%rax,8), %r9
               	movq	0xb0(%rsp,%rax,8), %rdi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	cmpq	%rdi, 0xc0(%rsp,%rax,8)
               	cmovleq	%r11, %r10
               	cmpq	%r10, %r9
               	jne	<addr>
               	movq	0x60(%rsp,%rax,8), %r9
               	movq	0xb0(%rsp,%rax,8), %r10
               	movq	$-0x1, %r11
               	cmpq	%r10, 0xc0(%rsp,%rax,8)
               	cmovlq	%rdx, %r11
               	cmpq	%r11, %r9
               	jne	<addr>
               	movq	0x70(%rsp,%rax,8), %r9
               	movq	0xb0(%rsp,%rax,8), %rdi
               	cmpq	%rdi, 0xc0(%rsp,%rax,8)
               	movq	%rdx, %rcx
               	cmoveq	%rsi, %rcx
               	cmpq	%rcx, %r9
               	jne	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xc0(%rsp), %xmm1
               	leaq	0xb0(%rsp), %rax
               	leaq	0x90(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0xb0(%rsp), %xmm2
               	leaq	0x70(%rsp), %rax
               	xorl	%ecx, %ecx
               	movq	%rcx, 0x70(%rsp)
               	movq	%rcx, 0x78(%rsp)
               	leaq	0x30(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x70(%rsp), %rax
               	movq	%rcx, 0x70(%rsp)
               	movq	$-0x1, %rsi
               	movq	%rsi, 0x78(%rsp)
               	leaq	0x40(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x70(%rsp), %rax
               	movq	%rsi, 0x70(%rsp)
               	movq	%rcx, 0x78(%rsp)
               	leaq	0x50(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x70(%rsp), %rax
               	movq	%rsi, 0x70(%rsp)
               	movq	%rsi, 0x78(%rsp)
               	leaq	0x60(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	vpcmpeqq	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movq	%rcx, %rax
               	movq	0x30(%rsp,%rax,8), %rdi
               	movq	0x90(%rsp,%rax,8), %r9
               	movq	$-0x1, %rbx
               	xorl	%ebp, %ebp
               	cmpq	%r9, 0x20(%rsp,%rax,8)
               	cmovaeq	%rbp, %rbx
               	cmpq	%rbx, %rdi
               	jne	<addr>
               	movq	0x40(%rsp,%rax,8), %r9
               	movq	0x90(%rsp,%rax,8), %r10
               	movq	$-0x1, %r11
               	xorl	%ebx, %ebx
               	cmpq	%r10, 0x20(%rsp,%rax,8)
               	cmovaq	%rbx, %r11
               	cmpq	%r11, %r9
               	jne	<addr>
               	movq	%cs:0x50(%rsp,%rax,8), %r9
               	movq	0x90(%rsp,%rax,8), %rdi
               	movq	$-0x1, %r10
               	xorl	%r11d, %r11d
               	cmpq	%rdi, 0x20(%rsp,%rax,8)
               	cmovbeq	%r11, %r10
               	cmpq	%r10, %r9
               	jne	<addr>
               	movq	0x60(%rsp,%rax,8), %r9
               	movq	0x90(%rsp,%rax,8), %r10
               	movq	$-0x1, %r11
               	cmpq	%r10, 0x20(%rsp,%rax,8)
               	cmovbq	%rcx, %r11
               	cmpq	%r11, %r9
               	jne	<addr>
               	movq	0x70(%rsp,%rax,8), %r9
               	movq	0x90(%rsp,%rax,8), %rdi
               	cmpq	%rdi, 0x20(%rsp,%rax,8)
               	movq	%rcx, %rdx
               	cmoveq	%rsi, %rdx
               	cmpq	%rdx, %r9
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	leaq	0x70(%rsp), %rcx
               	xorl	%eax, %eax
               	movl	$0x800f800, 0x70(%rsp)  # imm = 0x800F800
               	movl	$0x18d828f8, 0x74(%rsp) # imm = 0x18D828F8
               	movl	$0x20b84818, 0x78(%rsp) # imm = 0x20B84818
               	movl	$0x403800e0, 0x7c(%rsp) # imm = 0x403800E0
               	leaq	0x40(%rsp), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x70(%rsp), %rcx
               	movl	$0xffe0, 0x70(%rsp)     # imm = 0xFFE0
               	movl	$0xfe011f, 0x74(%rsp)   # imm = 0xFE011F
               	movl	$0x19fd0200, 0x78(%rsp) # imm = 0x19FD0200
               	movl	$0x20100e7, 0x7c(%rsp)  # imm = 0x20100E7
               	leaq	0x50(%rsp), %rsi
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rsi)
               	leaq	0x70(%rsp), %rcx
               	movl	$0x1f10, 0x70(%rsp)     # imm = 0x1F10
               	movl	$0x1f000f, 0x74(%rsp)   # imm = 0x1F000F
               	movl	$0xc1e0100, 0x78(%rsp)  # imm = 0xC1E0100
               	movl	$0x1000013, 0x7c(%rsp)  # imm = 0x1000013
               	leaq	0x60(%rsp), %rdi
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdi)
               	movsbq	0x40(%rsp,%rax), %r8
               	movsbq	0x10(%rsp,%rax), %rcx
               	movl	%ecx, %r9d
               	shll	$0x3, %r9d
               	movsbq	%r9b, %r9
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movsbq	%cs:0x50(%rsp,%rax), %r8
               	sarq	$0x2, %rcx
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	movzbq	%cs:0x60(%rsp,%rax), %r8
               	movzbq	%cs:0x80(%rsp,%rax), %rcx
               	shrq	$0x3, %rcx
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movswq	0xd8(%rsp), %rax
               	movl	%eax, %ecx
               	shll	$0x5, %ecx
               	movswq	%cx, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	sarq	$0xf, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movswq	0xda(%rsp), %rax
               	movl	%eax, %ecx
               	shll	$0x5, %ecx
               	movswq	%cx, %rcx
               	cmpl	$0x20, %ecx
               	jne	<addr>
               	sarq	$0xf, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movswq	0xdc(%rsp), %rax
               	movl	%eax, %ecx
               	shll	$0x5, %ecx
               	movswq	%cx, %rcx
               	cmpl	$0x2580, %ecx           # imm = 0x2580
               	jne	<addr>
               	sarq	$0xf, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movswq	0xde(%rsp), %rax
               	movl	%eax, %ecx
               	shll	$0x5, %ecx
               	movswq	%cx, %rcx
               	cmpl	$-0x40, %ecx
               	jne	<addr>
               	sarq	$0xf, %rax
               	cmpl	$-0x1, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	movups	0xa0(%rsp), %xmm1
               	movq	%rax, %xmm14
               	vpsubd	%xmm1, %xmm14, %xmm2
               	movups	%xmm2, 0x50(%rsp)
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vpxor	%xmm2, %xmm1, %xmm1
               	movups	%xmm1, 0x60(%rsp)
               	movups	0xc0(%rsp), %xmm1
               	movq	%rax, %xmm14
               	vpsubq	%xmm1, %xmm14, %xmm1
               	vpxor	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, 0x70(%rsp)
               	movl	0x50(%rsp), %ecx
               	movl	0xa0(%rsp), %eax
               	movl	%eax, %edx
               	negl	%edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movl	0x60(%rsp), %ecx
               	notl	%eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	0x54(%rsp), %ecx
               	movl	0xa4(%rsp), %eax
               	movl	%eax, %edx
               	negl	%edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movl	0x64(%rsp), %ecx
               	notl	%eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movl	0x58(%rsp), %ecx
               	movl	0xa8(%rsp), %eax
               	movl	%eax, %edx
               	negl	%edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movl	0x68(%rsp), %ecx
               	notl	%eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movl	0x5c(%rsp), %ecx
               	movl	0xac(%rsp), %eax
               	movl	%eax, %edx
               	negl	%edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movl	0x6c(%rsp), %ecx
               	notl	%eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	cmpq	$0x1, %rax
               	jne	<addr>
               	vpextrq	$0x1, %xmm1, %rax
               	cmpq	$-0x5, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	cmpb	$0x7f, 0x70(%rsp)
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	cmpb	$0x0, 0x71(%rsp)
               	jne	<addr>
               	cmpb	$-0x1, 0x72(%rsp)
               	jne	<addr>
               	cmpb	$-0x2, 0x73(%rsp)
               	jne	<addr>
               	cmpb	$-0x80, 0x74(%rsp)
               	jne	<addr>
               	cmpb	$-0x6, 0x75(%rsp)
               	jne	<addr>
               	cmpb	$0x4, 0x76(%rsp)
               	jne	<addr>
               	cmpb	$-0x4, 0x77(%rsp)
               	jne	<addr>
               	cmpb	$-0x4, 0x78(%rsp)
               	jne	<addr>
               	cmpb	$-0xa, 0x79(%rsp)
               	jne	<addr>
               	cmpb	$0x8, 0x7a(%rsp)
               	jne	<addr>
               	cmpb	$-0x65, 0x7b(%rsp)
               	jne	<addr>
               	cmpb	$0x63, 0x7c(%rsp)
               	jne	<addr>
               	cmpb	$-0x1, 0x7d(%rsp)
               	jne	<addr>
               	cmpb	$-0x8, 0x7e(%rsp)
               	jne	<addr>
               	cmpb	$-0x9, 0x7f(%rsp)
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
